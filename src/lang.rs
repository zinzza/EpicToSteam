use std::sync::LazyLock;

fn korean(id: u16) -> bool {
    // The low ten bits of a Windows LANGID identify the primary language.
    id & 0x03ff == 0x12
}

static KOREAN: LazyLock<bool> = LazyLock::new(|| {
    // SAFETY: this Win32 getter takes no arguments and has no preconditions.
    korean(unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() })
});

#[cfg(test)]
thread_local! {pub static TEST_LANG:std::cell::Cell<Option<bool>>=const{std::cell::Cell::new(None)};}

pub fn ko() -> bool {
    #[cfg(test)]
    if let Some(lang) = TEST_LANG.get() {
        return lang;
    }
    *KOREAN
}
pub fn tr(kr: &'static str, en: &'static str) -> &'static str {
    if ko() {
        kr
    } else {
        en
    }
}
pub fn games(n: usize) -> String {
    if n == 1 {
        "1 game".to_owned()
    } else {
        format!("{n} games")
    }
}
pub fn complete(removed: bool, count: usize, images: usize) -> String {
    let total = count * 4;
    match (ko(),removed){
        (true,true)=>format!("{count}개 해제 완료  ·  Steam을 다시 실행하세요"),
        (true,false)=>format!("{count}개 등록 완료  ·  이미지 {images}/{total}장 및 실행 파일 아이콘 연결  ·  Steam을 다시 실행하세요"),
        (false,true)=>format!("{} removed  ·  Restart Steam",games(count)),
        (false,false)=>format!("{} added  ·  {images}/{total} images and executable icons linked  ·  Restart Steam",games(count)),
    }
}
#[test]
fn ui_language_ids() {
    assert!(korean(0x0412));
    assert!(korean(0x0812));
    for id in [0, 0x0409, 0x0411, 0x0804, 0x0407] {
        assert!(!korean(id));
    }
}
