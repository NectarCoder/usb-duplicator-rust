//! Tests of `source.rs`.

use std::{
    collections::HashMap,
    fs,
    net::{SocketAddr, ToSocketAddrs},
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
};

use proptest::prelude::*;
use rstest::rstest;
use usb_duplicator::{
    files::CREATE_NO_WINDOW,
    source::{
        DriveLookup, Source, SourceError, is_forbidden, parse_host_address,
        parse_share_registry_path,
    },
};
use winsafe::GetComputerName;

use crate::{test_drive::TestDrive, test_file, test_folder};

#[rstest]
#[case::folder("D:\\My Media", "D:\\My Media", Some('D'))]
#[case::trailing_backslash("D:\\My Media\\", "D:\\My Media", Some('D'))]
#[case::quotes_and_spaces("  \"d:\\My Media\"  ", "d:\\My Media", Some('D'))]
#[case::forward_slashes("D:/My Media/x", "D:\\My Media\\x", Some('D'))]
#[case::whole_drive("D:\\", "D:\\", Some('D'))]
#[case::only_a_letter("D:", "D:\\", Some('D'))]
#[case::network_share("\\\\server\\share\\", "\\\\server\\share", None)]
#[case::network_folder("\\\\server\\share\\a", "\\\\server\\share\\a", None)]
fn folders_are_normalised(#[case] input: &str, #[case] folder: &str, #[case] drive: Option<char>) {
    let source = test_folder(input);
    assert_eq!(source.folder(), folder);
    assert_eq!(source.path(), folder);
    assert_eq!(source.file(), None);
    assert_eq!(source.drive(), drive);
}

#[rstest]
#[case::on_a_whole_drive("D:\\song.mp3", "D:\\", "song.mp3")]
#[case::in_a_folder("D:\\My Media\\song.mp3", "D:\\My Media", "song.mp3")]
#[case::on_a_network_share("\\\\server\\share\\a.mp3", "\\\\server\\share", "a.mp3")]
fn files_are_split_from_their_folder(
    #[case] input: &str,
    #[case] folder: &str,
    #[case] file: &str,
) {
    let source = test_file(input);
    assert_eq!(source.folder(), folder);
    assert_eq!(source.file(), Some(file));
    assert_eq!(source.path(), input);
}

#[rstest]
#[case::nothing("")]
#[case::spaces("  ")]
#[case::quotes("\"\"")]
fn empty_paths_are_rejected(#[case] input: &str) {
    assert_eq!(Source::from_input(input), Err(SourceError::Empty));
}

#[rstest]
#[case::relative("Media")]
#[case::relative_to_a_drive("D:Media")]
#[case::no_drive("\\Media")]
#[case::server_without_share("\\\\server")]
#[case::verbatim("\\\\?\\D:\\Media")]
#[case::device("\\\\.\\D:\\Media")]
#[case::another_command("D:\\a\" & del b")]
#[case::wildcard("D:\\*")]
#[case::line_break("D:\\a\nb")]
fn unusable_paths_are_rejected(#[case] input: &str) {
    assert_eq!(Source::from_input(input), Err(SourceError::Invalid));
}

/// Random text, and text that starts like a real path.
fn any_input() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        "[a-zA-Z]:[\\\\/].{0,20}",
        "\\\\\\\\[a-z]{1,4}\\\\[a-z]{1,4}.{0,20}",
    ]
}

proptest! {
    #[test]
    fn accepted_paths_are_safe_and_normalised(input in any_input(), is_file in any::<bool>()) {
        // Does not look for the file, because random network paths would take forever.
        if let Ok(source) = Source::new(&input, |_| is_file) {
            let path = source.path();
            prop_assert!(Path::new(&path).is_absolute(), "{}", path);
            prop_assert!(!path.chars().any(is_forbidden), "{}", path);
            prop_assert!(!path.contains('/'), "{}", path);
            prop_assert!(!path.ends_with('\\') || path.len() == 3, "{}", path);
            let first = path.chars().next().unwrap().to_ascii_uppercase();
            prop_assert_eq!(source.drive(), Some(first).filter(|c| *c != '\\'));
        }
    }
}

#[derive(Default)]
struct FakeLookup {
    dos_devices: HashMap<char, String>,
    network_targets: HashMap<char, String>,
    local_hosts: Vec<String>,
    local_shares: HashMap<String, String>,
    canonical: HashMap<String, String>,
}

impl FakeLookup {
    fn sample() -> Self {
        Self {
            dos_devices: HashMap::from([
                ('C', r"\Device\HarddiskVolume3".to_owned()),
                ('E', r"\Device\HarddiskVolume4".to_owned()),
                // F: shares the same physical volume as E:.
                ('F', r"\Device\HarddiskVolume4".to_owned()),
                ('S', r"\??\E:\Data".to_owned()),
                ('T', r"\??\S:\Nested".to_owned()),
                ('U', r"\??\UNC\fileserver\media".to_owned()),
                // Cyclic SUBST pair to verify termination.
                ('X', r"\??\Y:\".to_owned()),
                ('Y', r"\??\X:\".to_owned()),
            ]),
            network_targets: HashMap::from([
                ('N', r"\\fileserver\media".to_owned()),
                ('M', r"\\localhost\E$".to_owned()),
            ]),
            local_hosts: vec![
                "localhost".to_owned(),
                "127.0.0.1".to_owned(),
                "mypc".to_owned(),
                "mypc.corp.local".to_owned(),
            ],
            local_shares: HashMap::from([("mymedia".to_owned(), r"E:\Shared".to_owned())]),
            canonical: HashMap::from([(r"d:\link".to_owned(), r"E:\Media".to_owned())]),
        }
    }
}

impl DriveLookup for FakeLookup {
    fn dos_device(&self, drive: char) -> Option<String> {
        self.dos_devices.get(&drive.to_ascii_uppercase()).cloned()
    }

    fn network_target(&self, drive: char) -> Option<String> {
        self.network_targets
            .get(&drive.to_ascii_uppercase())
            .cloned()
    }

    fn is_local_host(&self, host: &str) -> bool {
        let host = host.trim_end_matches('.');
        self.local_hosts
            .iter()
            .any(|local| local.eq_ignore_ascii_case(host))
    }

    fn local_share_path(&self, share: &str) -> Option<String> {
        self.local_shares.get(&share.to_lowercase()).cloned()
    }

    fn canonicalize(&self, path: &Path) -> Option<String> {
        self.canonical.get(&path.to_str()?.to_lowercase()).cloned()
    }
}

#[rstest]
#[case::offline_same_letter(r"G:\Media", &['G'], true)]
#[case::offline_different_letter(r"G:\Media", &['H'], false)]
#[case::no_destinations(r"E:\Media", &[], false)]
#[case::localhost_admin_share(r"\\localhost\E$\Media", &['E'], true)]
#[case::localhost_trailing_dot_admin_share(r"\\localhost.\e$\Media", &['E'], true)]
#[case::loopback_ip_admin_share(r"\\127.0.0.1\E$\Media", &['E'], true)]
#[case::hostname_admin_share(r"\\MYPC\E$\Media", &['E'], true)]
#[case::fqdn_admin_share(r"\\mypc.corp.local\E$\Media", &['E'], true)]
#[case::localhost_admin_share_other_drive(r"\\localhost\E$\Media", &['C'], false)]
#[case::local_custom_share_same_drive(r"\\localhost\MyMedia\sub", &['E'], true)]
#[case::local_custom_share_other_drive(r"\\localhost\MyMedia\sub", &['C'], false)]
#[case::remote_share_same_letter_is_safe(r"\\fileserver\E$\Media", &['E'], false)]
#[case::remote_share_and_mapped_drive(r"\\fileserver\media\sub", &['N'], true)]
#[case::remote_other_share_and_mapped_drive(r"\\fileserver\other\sub", &['N'], false)]
#[case::mapped_drive_to_local_admin_share(r"E:\Media", &['M'], true)]
#[case::subst_source_to_host_drive(r"S:\sub", &['E'], true)]
#[case::host_source_inside_subst_dest(r"E:\Data\sub", &['S'], true)]
#[case::host_source_equal_to_subst_dest(r"E:\Data", &['S'], true)]
#[case::host_source_parent_of_subst_dest(r"E:\", &['S'], true)]
#[case::host_source_sibling_of_subst_dest(r"E:\Other", &['S'], false)]
#[case::prefix_boundary_is_not_a_conflict(r"E:\Data2\sub", &['S'], false)]
#[case::dot_dot_escaping_subst_target(r"E:\Data\..\Other", &['S'], false)]
#[case::dot_dot_entering_subst_target(r"E:\Other\..\Data\sub", &['S'], true)]
#[case::chained_subst_to_host_drive(r"T:\sub", &['E'], true)]
#[case::subst_to_unc_and_remote_source(r"\\fileserver\media\sub", &['U'], true)]
#[case::cyclic_subst_terminates(r"X:\sub", &['Z'], false)]
#[case::dual_drive_letters_same_volume(r"E:\Media", &['F'], true)]
#[case::junction_to_destination_drive(r"D:\Link\sub\song.mp3", &['E'], true)]
#[case::junction_to_unrelated_drive(r"D:\Link\sub\song.mp3", &['C'], false)]
fn aliased_drives_are_detected(
    #[case] source: &str,
    #[case] drives: &[char],
    #[case] conflict: bool,
) {
    let lookup = FakeLookup::sample();
    assert_eq!(
        test_folder(source).conflicts_with_drives_using(drives, &lookup),
        conflict
    );
}

#[rstest]
#[case::usual(
    "CSCFlags=0\0Path=E:\\SharedMedia\0Type=0\0\0",
    Some("E:\\SharedMedia")
)]
#[case::other_case("PATH=E:\\x\0\0", Some("E:\\x"))]
#[case::equals_sign_in_path("Path=E:\\a=b\0\0", Some("E:\\a=b"))]
#[case::other_characters_first("Naüé=1\0Path=E:\\Übung\0\0", Some("E:\\Übung"))]
#[case::missing("CSCFlags=0\0Type=0\0\0", None)]
#[case::nothing("", None)]
fn share_registry_entry_extracts_path(#[case] entries: &str, #[case] path: Option<&str>) {
    let raw: Vec<u16> = entries.encode_utf16().collect();
    assert_eq!(parse_share_registry_path(&raw).as_deref(), path);
}

#[test]
fn local_admin_shares_conflict_with_real_windows_lookup() {
    let pc = GetComputerName().unwrap();
    for source in [
        r"\\localhost\E$\Media".to_owned(),
        r"\\127.0.0.1\E$\Media".to_owned(),
        r"\\0--1.ipv6-literal.net\E$\Media".to_owned(),
        format!(r"\\{pc}\E$\Media"),
    ] {
        let parsed = test_folder(&source);
        assert!(parsed.conflicts_with_drives(&['E']), "{source}");
        assert!(!parsed.conflicts_with_drives(&['Z']), "{source}");
    }
    let unknown_share = test_folder(r"\\localhost\usb_duplicator_missing_share_xyz\sub");
    assert!(!unknown_share.conflicts_with_drives(&['E']));
}

#[rstest]
#[case::ipv4("192.0.2.1", Some("192.0.2.1:0"))]
#[case::ipv6("2001-db8--1.ipv6-literal.net", Some("[2001:db8::1]:0"))]
#[case::ipv6_upper_case("2001-DB8--1.IPV6-LITERAL.NET", Some("[2001:db8::1]:0"))]
#[case::ipv6_with_adapter("fe80--1s4.ipv6-literal.net", Some("[fe80::1%4]:0"))]
#[case::ipv6_with_invalid_adapter("fe80--1sx.ipv6-literal.net", None)]
#[case::name("fileserver", None)]
#[case::name_with_dashes("0--1", None)]
fn addresses_in_network_paths(#[case] host: &str, #[case] address: Option<&str>) {
    let address = address.map(|address| address.parse::<SocketAddr>().unwrap());
    assert_eq!(parse_host_address(host), address);
}

#[test]
fn own_network_addresses_conflict_with_real_windows_lookup() {
    let pc = GetComputerName().unwrap();
    let mut addresses = (pc.as_str(), 0).to_socket_addrs().unwrap().peekable();
    assert!(addresses.peek().is_some());
    for address in addresses {
        let host = match address {
            SocketAddr::V4(address) => address.ip().to_string(),
            SocketAddr::V6(address) => {
                let ip = address.ip().to_string().replace(':', "-");
                format!("{ip}s{}.ipv6-literal.net", address.scope_id())
            }
        };
        let source = test_folder(&format!(r"\\{host}\E$\Media"));
        assert!(source.conflicts_with_drives(&['E']), "{host}");
        assert!(!source.conflicts_with_drives(&['Z']), "{host}");
    }
}

#[rstest]
#[case::ipv4("192.0.2.1")]
#[case::ipv6("2001-db8--1.ipv6-literal.net")]
fn addresses_of_other_computers_do_not_conflict(#[case] host: &str) {
    let source = test_folder(&format!(r"\\{host}\E$\Media"));
    assert!(!source.conflicts_with_drives(&['E']));
}

#[test]
#[ignore = "creates temporary drive letters"]
fn subst_and_junction_aliases_conflict_with_destination() {
    let target = TestDrive::new();
    let host_drive = target.path().to_str().unwrap().chars().next().unwrap();

    // SUBST source -> host drive destination.
    let subst_root = test_folder(&format!("{}:\\", target.letter));
    assert!(subst_root.conflicts_with_drives(&[host_drive]));

    // Host source inside SUBST folder -> SUBST destination.
    let inside = target.path().join("song.mp3");
    fs::write(&inside, "x").unwrap();
    assert!(
        Source::from_input(inside.to_str().unwrap())
            .unwrap()
            .conflicts_with_drives(&[target.letter])
    );

    // Disjoint sibling folder on the same host drive -> safe.
    let sibling = tempfile::tempdir().unwrap();
    assert!(
        !Source::from_input(sibling.path().to_str().unwrap())
            .unwrap()
            .conflicts_with_drives(&[target.letter])
    );

    // NTFS junction pointing into the SUBST drive's backing folder -> conflict.
    let junction = sibling.path().join("link");
    let status = Command::new("cmd")
        .args([
            "/d",
            "/c",
            "mklink",
            "/J",
            junction.to_str().unwrap(),
            target.path().to_str().unwrap(),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
    let via_junction = junction.join("song.mp3");
    assert!(
        Source::from_input(via_junction.to_str().unwrap())
            .unwrap()
            .conflicts_with_drives(&[target.letter])
    );
}
