# Developing Unibox

How to change, build, push and install Unibox, written for whoever picks it up next, agents
included. `CLAUDE.md` has the rules for the code itself; `README.md` has what the app does.

## Where the work happens

Everything runs on Daniel's Windows PC, **inside WSL (Ubuntu)**. The checkout is `~/unibox`
there, which Windows sees as `\\wsl.localhost\Ubuntu\home\daniel\unibox`. Only WSL has the
GitHub key and the Rust toolchain. Windows has neither.

| Where you are running | Edit | Build and test | Install for Windows | Push |
|---|---|---|---|---|
| A WSL shell on the PC | yes | yes | yes | yes |
| Windows on the PC (PowerShell, Git Bash, a `\\wsl.localhost\…` folder) | yes | through WSL | through WSL | through WSL |
| A cloud container or another machine | yes | Linux build and tests only | no | no |

**From Windows**, run every command inside WSL rather than with Windows tools:

```powershell
wsl -e bash -lc 'cd ~/unibox && ./build.sh windows'
wsl -e bash -lc 'cd ~/unibox && git push origin master'
```

Don't run Windows `git` on the `\\wsl.localhost` checkout. It stops at once with
`fatal: detected dubious ownership in repository`, and even with that overridden it has no
SSH key for GitHub (there is none in `C:\Users\me\.ssh`), so pushes fail with
`Permission denied (publickey)`. It can also change line endings and file modes. Don't add a
`safe.directory` exception to get round it. Editing files from Windows is fine.

**From a cloud container or another machine**, you can clone the repository (it is public),
make changes, and run `cargo test` and the fake servers. You cannot push or install. Commit on
a branch named for the change and stop there. Say in your reply that the commits still need
pushing from the PC, and give the branch name, or a `git format-patch` file if the container
will not last. Don't try to get round the missing credentials.

## Git

- Remote: `origin` is `git@github.com:deardaniel/unibox.git` (public), default branch `master`.
- Pushing uses the SSH key in WSL's `~/.ssh`. `ssh -T git@github.com` should answer
  "Hi deardaniel!". The GitHub CLI is at `~/.local/bin/gh`, logged in as `deardaniel`.
- Work on `master`. Commit each logical change on its own and push it right away
  (`git push origin master`). Always push before installing: what Daniel runs should be on
  GitHub.
- Temporary work, such as debug logging, goes on a branch (`debug/<what>`), never on `master`.
  Before starting, run `git branch --show-current`: a debug branch may still be checked out
  from earlier work.
- End commit messages with the attribution line the session asks for.

## Toolchain (in WSL)

- Rust, through rustup, in `~/.cargo`, with the `x86_64-pc-windows-gnullvm` target added.
- [llvm-mingw](https://github.com/mstorsjo/llvm-mingw) in `~/.local/opt/llvm-mingw`, for the
  Windows cross-compile.

Neither is on `PATH`; `build.sh` adds both. `/usr/bin/rustc` is an old apt Rust with no cargo,
so ignore it. `.cargo/config.toml` picks the linker and links statically. Plain `cargo` needs
`PATH="$HOME/.cargo/bin:$PATH"` in front of it.

To set it up somewhere new: install rustup, run `rustup target add x86_64-pc-windows-gnullvm`,
and unpack an llvm-mingw `ucrt-ubuntu-x86_64` release into `~/.local/opt/llvm-mingw`. No MSVC
or Visual Studio is needed.

## Build and test

```sh
./build.sh                                   # Linux debug build: target/debug/unibox
./build.sh windows                           # target/x86_64-pc-windows-gnullvm/release/unibox.exe
PATH="$HOME/.cargo/bin:$PATH" cargo test     # Rust tests
```

`cargo test` does not rebuild `target/debug/unibox`. Run `./build.sh` before starting the dev
server, or it serves the old code. The interface in `ui/` is built into the binary, unless
`UNIBOX_UI_DIR` points the server at the folder instead (see below).

## Try a change without real mail

README, "Developing without real mail", has the commands: `tests/fake_gmail.py` as the IMAP
server and `target/debug/unibox --serve` on a port other than 47821. Then:

- Add an account with any address and any password, through the page or
  `POST /api/accounts {"email":…,"password":…}`.
- The server refuses a `POST` without a matching `Origin` header. From curl, add
  `-H 'Origin: http://127.0.0.1:<port>' -H 'Content-Type: application/json'`.
- Drive the page in a browser (Playwright works) to see an interface change working. Look at
  it in both light and dark (see `DESIGN.md`).
- Stopping the servers from an agent's shell: `pkill -f <pattern>` also kills the shell that
  runs it when the pattern appears in the command. Use a bracket, as in
  `pgrep -f 'tests/[f]ake_gmail' | xargs -r kill`.

## Install and run it on the PC

```sh
./install.sh
cd /mnt/c && /mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe -NoProfile \
  -Command 'Start-Process (Join-Path $env:LOCALAPPDATA "Programs\Unibox\unibox.exe")'
/mnt/c/Windows/System32/tasklist.exe /FI "IMAGENAME eq unibox.exe"   # check it is running
```

- `install.sh` builds the `.exe` and closes the running app and its windows. It then copies the
  app with `WebView2Loader.dll` (it won't start without it) to
  `%LOCALAPPDATA%\Programs\Unibox` and updates the Start Menu shortcut. It does not start the
  app again, hence the second command.
- Start it with PowerShell's `Start-Process` as above. `cmd.exe /c start` gets the quoting
  wrong ("Windows cannot find '\\'") and waits until the app exits. Running the command from
  `/mnt/c` avoids Windows complaining about a UNC working folder.
- If the copy fails with `cp: cannot create regular file … Invalid argument`, the old `.exe`
  was still locked. Run `/mnt/c/Windows/System32/taskkill.exe /IM unibox.exe /F`, wait a few
  seconds, and run `install.sh` again.
- "unibox-mcp.exe is in use; kept the copy that is there" is expected while Claude Desktop
  has the MCP server open. It only changes when the MCP tools change. Restart Claude Desktop
  to pick it up.
- Installing closes the window Daniel is using. Install once per batch of changes, not after
  every edit.
- Mail and settings live in `%LOCALAPPDATA%\Unibox` (`/mnt/c/Users/me/AppData/Local/Unibox`).
  `unibox.log` there and the Doctor (`g` `d`) show what the app did. Look at counts and logs,
  never at the content of Daniel's mail beyond what he points you to.

## Before you say it is done

1. `cargo test` passes, and the change was tried in the app: with the fake server, then
   installed when it affects real mail.
2. Everything in `CLAUDE.md` → "Keep everything in step" has been updated.
3. The change is committed and pushed. If you could not push, say so plainly.
