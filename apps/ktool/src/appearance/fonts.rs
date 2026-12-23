pub(crate) fn load_fonts() -> Vec<std::borrow::Cow<'static, [u8]>> {
    vec![
        include_bytes!("./Hack-Regular.ttf").as_slice().into(),
        include_bytes!("./Inter-Regular.ttf").as_slice().into(),
        include_bytes!("./Inter-SemiBold.ttf").as_slice().into(),
    ]
}
