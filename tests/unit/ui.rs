//! Tests of the `ui` helper modules.

mod images {
    use rstest::rstest;
    use usb_duplicator::ui::images::scale;

    #[test]
    fn same_size_keeps_pixels() {
        let rgba = [
            10, 20, 30, 255, 1, 2, 3, 0, 40, 50, 60, 255, 70, 80, 90, 255,
        ];
        assert_eq!(
            scale(&rgba, (2, 2), 2, false),
            [
                30, 20, 10, 255, 0, 0, 0, 0, 60, 50, 40, 255, 90, 80, 70, 255
            ]
        );
        assert_eq!(scale(&rgba, (2, 2), 2, true)[4..8], [255, 255, 255, 255]);
    }

    #[rstest]
    #[case::one_pixel(1)]
    #[case::smaller(3)]
    #[case::same_size(4)]
    #[case::larger(9)]
    fn plain_colours_survive_scaling(#[case] size: usize) {
        let rgba = [200, 100, 50, 255].repeat(16);
        let scaled = scale(&rgba, (4, 4), size, false);
        assert_eq!(scaled, [50, 100, 200, 255].repeat(size * size));
    }
}

mod scale {
    use rstest::rstest;
    use usb_duplicator::ui::scale::fitting_dpi;

    /// Size of the contents of the main window.
    const CLIENT: (i32, i32) = (1097, 707);

    #[rstest]
    #[case::full_hd_at_100_percent(96, (1904, 973))]
    #[case::full_hd_at_125_percent(120, (1902, 948))]
    fn scaling_is_kept_if_the_window_fits(#[case] dpi: i32, #[case] available: (i32, i32)) {
        assert_eq!(fitting_dpi(dpi, CLIENT, available), dpi);
    }

    #[rstest]
    #[case::full_hd_at_150_percent(144, (1898, 922))]
    #[case::small_screen_at_100_percent(96, (1350, 661))]
    #[case::small_screen_at_125_percent(120, (1348, 636))]
    fn scaling_is_reduced_if_the_window_is_too_large(
        #[case] dpi: i32,
        #[case] available: (i32, i32),
    ) {
        let reduced = fitting_dpi(dpi, CLIENT, available);
        assert!(reduced < dpi);
        assert!(CLIENT.0 * reduced / 96 <= available.0);
        assert!(CLIENT.1 * reduced / 96 <= available.1);
    }
}

mod text {
    use usb_duplicator::ui::text::read;
    use winsafe::{AtomStr, HINSTANCE, HWND, IdMenu, POINT, SIZE, SetLastError, co};

    #[test]
    fn empty_text_is_not_an_error_after_an_unrelated_failure() {
        // SAFETY: "EDIT" is a system class, and no creation data is passed.
        let control = unsafe {
            HWND::CreateWindowEx(
                co::WS_EX::default(),
                AtomStr::from_str("EDIT"),
                None,
                co::WS::default(),
                POINT::with(0, 0),
                SIZE::with(10, 10),
                None,
                IdMenu::None,
                &HINSTANCE::GetModuleHandle(None).unwrap(),
                None,
            )
        }
        .unwrap();
        SetLastError(co::ERROR::INVALID_WINDOW_HANDLE);
        assert_eq!(read(&control).unwrap(), "");
        control.SetWindowText("D:\\My Media").unwrap();
        assert_eq!(read(&control).unwrap(), "D:\\My Media");
        control.DestroyWindow().unwrap();
    }
}
