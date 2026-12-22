# EpicToSteam quick guide

[Download for Windows x64](https://github.com/zinzza/EpicToSteam/releases/latest/download/EpicToSteam.exe) · [한국어](manual-ko.md) · [Home](../README.md)

## Get ready on your PC

Sign in to Steam and the Epic Games Launcher. Install a game in Epic and launch it once on your PC to complete updates and sign-in. Run EpicToSteam.exe. The app is portable and unsigned. It uses English unless your Windows display language is Korean.

To check the download, run the following command in PowerShell in the download folder and compare the result with the EpicToSteam.exe entry in [SHA256SUMS.txt](https://github.com/zinzza/EpicToSteam/releases/latest/download/SHA256SUMS.txt).

~~~powershell
Get-FileHash .\EpicToSteam.exe -Algorithm SHA256
~~~

## Add games

1. Check the Steam profile in the upper right. Click **Refresh** after installing new games. Only installed titles are detected.
2. Select games in **Grid** or **List**. A blue Steam badge means the game is already in Steam. An amber exclamation mark means a possible match needs review. Hover for details.
3. Wait for artwork to finish loading. Click **Add to Steam**. Finish playing and let Steam Cloud sync first.
4. If Steam is running, choose **Exit Steam and add** to approve the shutdown. **Restart Steam afterwards** is checked by default. **Cancel** or Esc leaves Steam and your library untouched. If Steam is closed, confirm the selection and start Steam yourself afterwards.
5. Check the bottom bar for the result. Artwork availability varies by game. The shortcut uses the game executable for its icon.

## Play on TV

Try the new shortcut in the PC Steam library first. Close the game and leave Steam running. Open Steam Link on the TV, connect to the same PC and select the game. The game runs on the PC. Epic sign-in, controller support and streaming behavior can vary by title.

## Remove shortcuts

Choose **In Steam → Remove shortcuts**, select the games, and choose **Remove from Steam**. Confirm the exit request if prompted. This removes shortcuts created by EpicToSteam and its unchanged artwork. Your games, saves and manually added shortcuts are preserved.

## Troubleshooting

- **Disabled action.** Check your selection and wait for artwork to finish loading.
- **Steam did not exit.** The app waits up to 60 seconds and never forces Steam to close. Check for a sync or confirmation window, then try again.
- **Red status text.** Hover over the message for details. If only the restart failed, open Steam and check the library before retrying.
- **Only the launcher appears.** Check your PC for login prompts and test controller input locally.
- **Restore a backup.** Exit Steam. Save a copy of the current profile’s config folder. Find the matching account and time in %LOCALAPPDATA%\EpicToSteam\backups. Restore shortcuts.vdf into Steam’s userdata\<account>\config and backed-up PNGs into its grid folder. A no-previous-file marker means the profile originally had no shortcuts file. Restoring an earlier backup can affect shortcuts added since then.

To update, close EpicToSteam and replace the executable. Removing the executable leaves your shortcuts, local cache and backups in place.
