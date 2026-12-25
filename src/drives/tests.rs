//! Tests of `drives.rs`.

use rstest::rstest;

use super::*;

#[rstest]
#[case::several("x,y,z", "XYZ")]
#[case::spaces_and_duplicates(" e , E", "E")]
#[case::two_letters("ab", "")]
#[case::digit("1", "")]
#[case::nothing("", "")]
#[case::commas_at_the_end("e,f,,,", "EF")]
#[case::only_commas(",,,", "")]
#[case::comma_at_the_start(",e", "E")]
#[case::sorted_with_c_drive("z,c,a", "ACZ")]
#[case::only_c_drive("C", "C")]
#[case::colon("c:", "")]
#[case::missing_comma("e f,g", "G")]
#[case::becomes_two_letters("ß", "")]
#[case::becomes_a_drive_letter("ı", "I")]
#[case::semicolon("e;f", "")]
#[case::tab("e,\tf", "E")]
#[case::accent("é,h", "H")]
#[case::all_letters(
    "a,b,c,d,e,f,g,h,i,j,k,l,m,n,o,p,q,r,s,t,u,v,w,x,y,z",
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
)]
fn manual_input(#[case] input: &str, #[case] letters: &str) {
    let drives = parse_manual_input(input);
    assert_eq!(drives.iter().collect::<String>(), letters);
    let warning = if letters.contains('C') {
        C_DRIVE_ENTERED
    } else {
        ""
    };
    assert_eq!(manual_c_drive_warning(&drives), warning);
}

#[test]
fn lists_have_one_drive_per_line() {
    assert_eq!(format_list(&['E', 'F']), "E:\r\nF:\r\n");
    assert_eq!(format_list(&[]), "");
}

#[test]
fn labels_keep_their_order() {
    assert_eq!(from_labels(&["G:", "C:", "E:"]), ['G', 'C', 'E']);
    assert!(from_labels::<&str>(&[]).is_empty());
}
