//! Tests of the `ui` helper modules.

mod images {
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

    #[test]
    fn plain_colours_survive_scaling() {
        let rgba = [200, 100, 50, 255].repeat(16);
        for size in [1, 3, 4, 9] {
            let scaled = scale(&rgba, (4, 4), size, false);
            assert_eq!(scaled, [50, 100, 200, 255].repeat(size * size));
        }
    }
}

mod scale {
    use usb_duplicator::ui::scale::fitting_dpi;

    #[test]
    fn scaling_is_only_reduced_if_needed() {
        let client = (1097, 707);
        // Full HD at 100% and 125%.
        assert_eq!(fitting_dpi(96, client, (1904, 973)), 96);
        assert_eq!(fitting_dpi(120, client, (1902, 948)), 120);
        // Full HD at 150%, and 1366 x 768 at 100% and 125%.
        for (dpi, available) in [(144, (1898, 922)), (96, (1350, 661)), (120, (1348, 636))] {
            let reduced = fitting_dpi(dpi, client, available);
            assert!(reduced < dpi);
            assert!(client.0 * reduced / 96 <= available.0);
            assert!(client.1 * reduced / 96 <= available.1);
        }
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
