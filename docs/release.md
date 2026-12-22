# Windows 배포 절차

사용자가 배포를 요청하면 이 문서를 따른다. 일반 커밋이나 푸시만으로는 공개하지 않는다. GitHub 저장소의 main과 연결된 Windows x64 환경에서 실행한다.

## 첫 준비

- Rust MSVC, rustfmt, clippy, Visual Studio C++ 빌드 도구와 Windows SDK, PowerShell 7.3 이상, Git, GitHub CLI를 설치한다.
- 공개할 때는 gh auth status로 zinzza/EpicToSteam에 릴리스 권한이 있는 계정인지 확인한다.
- 버전은 Cargo.toml의 package.version을 따른다. 0.1.0은 v0.1, 0.1.1은 v0.1.1, 0.2.0은 v0.2로 표기한다.

## 다음 배포 요청을 받으면

1. [규칙](Rules/README.md)을 확인하고 main을 갱신한다. 기존 공개 버전과 변경 범위를 확인한다. 버전이 지정되지 않으면 기존 릴리스를 덮어쓰지 말고 다음 패치 번호를 사용한다.
2. Cargo.toml을 갱신하고 cargo check로 Cargo.lock을 맞춘다. docs/releases 폴더에 태그와 같은 이름의 Markdown 파일로 한·영 변경 사항과 주의점을 쓴다.
3. 아래의 로컬 준비 명령으로 포맷, 린트, 자동 테스트, 정적 런타임 빌드와 체크섬 생성을 확인한다. 필요하면 cargo test --locked -- --include-ignored로 로컬 설치를 읽기 전용 검사한다. 이 검사는 에픽과 Steam이 있는 PC에서만 실행한다.
4. 검증한 변경을 커밋하고 main에 푸시한다. 작업 트리가 깨끗한지 확인한다.
5. 공개 명령을 실행한다. 새 영상도 함께 배포할 때만 -IncludeVideo를 추가한다. 영상과 포스터 파일은 각각 dist/EpicToSteam-15s.mp4, dist/EpicToSteam-preview.jpg여야 한다. 소개 영상 링크는 새 영상이 있을 때만 갱신한다.
6. 릴리스의 공개 여부와 최신 다운로드 주소를 확인하고 사용자에게 링크를 전달한다. 업로드 후 검증에서 실패하면 먼저 gh release view로 상태를 확인한다. 발행된 태그를 재사용하지 않는다.

~~~powershell
# 빌드 및 검증만 수행
pwsh -NoProfile -File ./scripts/release.ps1

# 사용자가 배포를 요청한 경우
pwsh -NoProfile -File ./scripts/release.ps1 -Publish
~~~

[최신 실행 파일](https://github.com/zinzza/EpicToSteam/releases/latest/download/EpicToSteam.exe) · [최신 체크섬](https://github.com/zinzza/EpicToSteam/releases/latest/download/SHA256SUMS.txt)

배포 파일은 dist에 생성된다. Git에는 코드와 문서만 커밋한다. 앱 자체의 버전과 아이콘은 build.rs에서 설정한다. 코드 서명은 현재 적용하지 않는다. 사용자 프로필, 설치 기록과 게임 이미지 원본은 배포 파일에 포함하지 않는다.
