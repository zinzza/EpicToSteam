# EpicToSteam

Windows에서 에픽 게임을 선택해 Steam 외부 게임으로 일괄 등록하고 관리하는 한국어와 영어를 지원하는 Rust 앱입니다. Android TV의 Steam Link에서 PC 라이브러리를 이용하는 환경을 목표로 합니다. 현재 첫 검증판이며 게임별 인증, 화면 전환과 컨트롤러 호환성은 다를 수 있습니다.

앱을 시작할 때 Windows 표시 언어가 한국어이면 한국어로, 다른 언어이면 영어로 표시합니다. 하단의 선택 개수와 작업 버튼 사이에서 작업 결과를 확인할 수 있습니다. 오류는 붉은색으로 표시되며 긴 메시지에 마우스를 올리면 전체 내용이 보입니다.

The app uses Korean when the Windows display language is Korean and English otherwise. Select games and choose **Add to Steam**. If Steam is running, you must approve exiting Steam before any changes. Cancel to leave Steam and your library untouched. Restarting Steam afterwards is optional. Hover over a red error message in the bottom bar to read the full details.

## 사용 방법

1. PC에서 에픽 런처와 Steam에 로그인한 뒤 게임 설치를 완료합니다. EpicToSteam을 열어 Steam 프로필을 확인합니다.
2. 타일이나 목록에서 게임을 선택합니다. 파란 Steam 아이콘은 이미 등록된 항목입니다. 마우스를 올리면 상세 상태를 볼 수 있습니다.
3. 이미지 준비가 끝나면 ‘Steam에 등록’을 누르고 대상 게임을 확인합니다. Steam이 열려 있으면 종료 여부를 묻습니다. 동의할 때만 ‘Steam 종료 후 등록’을 누르세요. 취소하거나 Esc를 누르면 Steam과 라이브러리는 그대로 유지됩니다.
4. ‘작업 후 Steam 다시 실행’은 기본으로 선택됩니다. 처음부터 Steam이 꺼져 있거나 재실행을 해제했다면 나중에 직접 실행합니다. 거실 Steam Link에서 라이브러리를 열어 실행합니다.
5. 해제할 때는 ‘등록됨 → 등록 해제 모드’를 사용합니다. 이 앱이 등록한 게임의 바로가기와 변경되지 않은 관리 이미지만 정리합니다.

해제할 때도 같은 방식으로 동의를 받습니다. 정상 종료를 최대 60초 기다리며 종료를 확인하지 못하면 강제 종료와 파일 변경 없이 중단합니다. 기존 수동 등록과 이름 충돌은 중복 방지를 위해 선택할 수 없습니다. 캐시 및 백업은 %LOCALAPPDATA%\EpicToSteam 아래에 저장합니다. 자세한 내용은 [연동 문서](docs/연동.md)를 참고하세요.

## Windows에서 빌드 및 검증

Rust MSVC 툴체인과 Visual Studio C++ 빌드 도구가 필요합니다.

~~~powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
.\target\release\EpicToSteam.exe
~~~

로컬 설치 검사는 선택 사항입니다. 설치된 에픽 게임과 Steam 프로필, 런처가 있어야 합니다. 네 종류의 이미지가 모두 제공되는 환경에서만 전체 이미지 검사가 통과합니다. 에픽 CDN을 사용하며 앱 캐시에만 이미지를 저장합니다.

~~~powershell
cargo test local_read_only -- --ignored
~~~

[기획과 설계](docs/README.md) · [개발 규칙](docs/Rules/README.md) · [진행 중인 이슈](https://github.com/zinzza/EpicToSteam/issues/1)
