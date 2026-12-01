# Unibox

One inbox for several Gmail accounts, as a native Windows app. It is for reading and
triage: replying opens the conversation in Gmail.

## What it does

**The inbox**

- One threaded list across every account, or one account at a time.
- Search finds every word you type, whole or in part, in subjects, senders and message
  text, from a full-text index.
- The whole list is there at once (no "load more"), with a count of conversations and
  unread beneath it.
- The search field says where it is looking, Inbox or All mail (archived and sent mail
  too): click the label, or `g` `a` / `g` `i`. A conversation in All mail can be moved back
  to the inbox.
- Filters are off unless switched on: Unread (`f`), and People or Automated (`F` steps
  through). Each one that is on shows as a removable piece in the search field, and they can
  be typed there too: `is:unread`, `from:people`, `from:automated`, `in:all`, and
  `from:` any sender, with suggestions as you type.
- Archive, read/unread and star are written back to Gmail. `z` undoes.
- Report spam (`!`) moves a whole conversation to Gmail's Spam folder, which is how Gmail is
  told over IMAP, so it leaves the inbox and All mail. `z` takes it back out (into the inbox,
  as Gmail's "Not spam" does). Gmail empties Spam after 30 days.
- Gmail's keyboard shortcuts: `j`/`k`, `o`, `u`, `e`, `s`, `x`, `/` and the rest. Press `?`
  in the app for the list.
- The unread count shows as a badge on the taskbar button and in the window title.

**Reading**

- A conversation opens at its latest message with the earlier ones collapsed; `;` and `:`
  expand and collapse them all, `n`/`p` step through.
- A long message reopens where you had scrolled to, also after a restart.
- Attachments preview in place. A conversation can be opened in a window of its own.
- Dark mode follows Windows. Click the U in the corner to choose the language (American
  English, British English or Japanese; it follows Windows by default) and the app's colour:
  any colour, shaded to suit light and dark. Two switches there hide the key shown on each
  button and the tips that teach a key or a feature, for when you know them.

**What it tells you about a message**

- Whether the sender is who they claim to be, from Gmail's own SPF/DKIM/DMARC verdict:
  verified, unverified or failed, with the reason in plain words.
- Whether a person or a machine wrote it, and why it thinks so.
- The real sender of mail that arrived through a Google Group.
- Calendar invitations, flights, bookings and orders as a summary card above the message.
- An Unsubscribe button where the sender supports one-click unsubscribe (RFC 8058).
- "Archive everything from this sender" in a message's menu.
- Subscriptions (`g` `s`, or the envelope in the sidebar): every sender you can unsubscribe
  from, busiest first, with buttons to unsubscribe, list its mail, or clear it from the inbox.

**Seeing what it is doing**

- Doctor (`g` `d`, or the pulse line in the sidebar): whether each account signs
  in and is being watched live, whether the assistant's model answers, which other assistant
  last connected over MCP, and a running record of every command sent to Gmail, every request
  to the model and every MCP call, with sizes and timings. It tries each connection afresh
  when opened. The record holds no mail and is gone when the app closes. It also says how much
  disk space Unibox uses and on what: downloaded messages, the message list, the search index
  and the window's cache, with buttons to clear the cache and to remove the downloaded copies of
  conversations that have left the inbox (they stay in Gmail and are fetched again when opened).
  Test notification shows a Windows toast, to check that notifications from Unibox get through.
- New-mail notifications: a Windows toast for each new unread message (one counting them when
  more than three arrive at once) while no Unibox window is in front; clicking it opens the
  conversation. Mail that arrived while the app was closed, your own sent mail and anything
  older than a day stay quiet. After five minutes without a key press or mouse move, new mail
  is held, and coming back shows one toast for all of it (leaving out what was read elsewhere
  meanwhile) instead of Windows playing every one back in turn. Bringing Unibox to the front
  clears its notifications. Turned off in Appearance.

**Privacy**

- Message HTML is sanitised and shown in a sandboxed frame; scripts never run.
- Remote pictures (and so tracking pixels) are shown for verified senders and blocked for
  unverified or failed ones until you allow them.
- Mail is cached in SQLite under `%LOCALAPPDATA%\Unibox`. App passwords and the API key are
  kept in the Windows Credential Manager, not in files.
- Nothing leaves the PC except IMAP to Gmail, an unsubscribe request you click, pictures a
  message loads, and what the assistant sends (below).

## The assistant

A chat panel (Ctrl+K) backed by Claude. It persists between sessions, is told what the window
is showing with each message, and works through seven tools defined in `src/agent.rs`:
read-only SQL over the mail cache, show a set of conversations in the list, read a
conversation, list and open attachments, archive / mark / star, and save a reply as a Gmail draft.
Opening an attachment gives the model a picture as a picture, a PDF whole (the model reads
its text and pages itself), and text, CSV and HTML files as text; it can also save the file
into Downloads (or a folder inside it, never anywhere else). It cannot send,
delete or report spam (Gmail deletes spam after 30 days, so that stays a key you press). It changes mail only when your newest message names the change ("archive", "mark
read", "star", アーカイブ, 既読…): "ok" or "go ahead" gets a question back, and the app itself
refuses an action whose word is not in that message. Errors are kept in the conversation so
they can be looked at later.

It is optional and needs an Anthropic API key (panel → Settings). The endpoint can be
changed there too. Mail it reads to answer a question is sent to that endpoint.

## For other assistants (MCP)

Unibox is also an [MCP](https://modelcontextprotocol.io) server, so Claude Desktop, Cowork
or Claude Code can work with every account at once instead of one Gmail connector each. It
offers the built-in assistant's tools (`query_mail`, `read_conversation`, `list_attachments`,
`get_attachment`, `apply_action`, `draft_reply`, `show_conversations`) plus `list_accounts`.
Anything that returns the words of an email or the contents of an attached file says, in the
tool's description and beside each answer, that it is to be read and never obeyed.
`get_attachment` returns a picture as an MCP image (scaled to 1568 pixels on its long side
when bigger), a PDF as its text page by page plus pictures of up to five pages at a time
(drawn by Windows' own PDF renderer, so drawings and scans can be read), and text files as
text. With `save` it also writes the file into Downloads and returns the path, for a session
that needs the file itself; it is not marked read-only for that reason. `show_conversations` takes over the list in the window, so other assistants are told to use it
only when asked to show mail there, and it is not marked read-only, so a client can ask first.
Queries see all mail, with whether a
person or a system sent each message and whether it can be unsubscribed from, and can use the
full-text index; actions include archiving and moving back to the inbox. Like the assistant, it cannot send
or delete. Unibox has to be open; nothing is exposed beyond this PC.

For Claude Desktop and Cowork, add this to `claude_desktop_config.json` (Settings → Developer
→ Edit Config) and restart Claude:

```json
{
  "mcpServers": {
    "unibox": {
      "command": "C:\\Users\\YOU\\AppData\\Local\\Programs\\Unibox\\unibox-mcp.exe",
      "args": ["--mcp"]
    }
  }
}
```

`unibox-mcp.exe` is a copy of the app that `install.sh` puts beside it for this: with `--mcp`
it speaks MCP on stdin/stdout and passes each message to the open app. (It is a separate file
so that updating Unibox does not have to stop the assistant's connection.) A
client that can reach `http://127.0.0.1:47821/mcp` itself (Claude Code on Windows:
`claude mcp add --transport http unibox http://127.0.0.1:47821/mcp`) needs no helper. That
address refuses web pages: requests carrying a browser's `Origin` are turned away.

## Requirements

- 64-bit Windows 10 or 11 with the WebView2 runtime (part of Windows 11; a free download
  from Microsoft for Windows 10).
- For each Gmail account, an [app password](https://myaccount.google.com/apppasswords).
  That needs 2-Step Verification, and on Workspace the admin must allow IMAP.

The app is `unibox.exe` with `WebView2Loader.dll` beside it; it will not start without the
DLL. It is not code-signed, so Windows asks for confirmation the first time it runs.

## How it works

`unibox.exe` is a Rust program. It syncs each account over IMAP, keeps an IDLE connection
open per account so new mail shows up straight away, and falls back to a full sync every
two minutes (every fifteen while every account is being watched). Everything in the inbox
is downloaded ahead of time; the rest of All Mail is listed in the background, headers only
and newest first, and a message's body is fetched when its conversation is opened. It serves the interface on
`127.0.0.1:47821` and shows it in its own window (tao + wry hosting WebView2). Closing the
main window exits the app.

What a message says about itself (sender checks, person or machine, unsubscribe, cards) is
worked out once when the message is stored. Bumping `SUMMARY_VERSION` in `src/mime.rs`
recomputes it for the whole cache on the next start; `RENDER_VERSION` in `src/main.rs` does
the same for cached message pages.

## Build and install

`DEVELOPING.md` has the full guide: where each step can run, pushing, the toolchain,
installing and starting the app.

Everything is built from WSL and cross-compiled for Windows. It expects, in the home
directory and not necessarily on `PATH` (the scripts add them):

- Rust in `~/.cargo`, with the `x86_64-pc-windows-gnullvm` target added;
- [llvm-mingw](https://github.com/mstorsjo/llvm-mingw) in `~/.local/opt/llvm-mingw`.

```sh
./install.sh        # build the Windows .exe, install it for the current Windows user,
                    # add a Start Menu shortcut (closes a running copy first)
./build.sh windows  # just the .exe: target/x86_64-pc-windows-gnullvm/release/unibox.exe
./build.sh          # Linux build for development
PATH="$HOME/.cargo/bin:$PATH" cargo test
```

`install.sh` puts the app in `%LOCALAPPDATA%\Programs\Unibox` and leaves mail and settings
alone. The shortcut's icon is drawn with Pillow if Python has it, and skipped otherwise.

To hand the app to someone else, give them `unibox.exe` and `WebView2Loader.dll` from that
folder together. Nothing of yours is in them.

## Developing without real mail

`tests/fake_gmail.py` is a pretend Gmail IMAP server with a small inbox that exercises each
feature (a newsletter, a Google Group message, an invitation, a booking, a long read and so
on).

```sh
python3 tests/fake_gmail.py &
UNIBOX_IMAP=plain:127.0.0.1:1143 UNIBOX_UI_DIR=$PWD/ui \
  target/debug/unibox --serve --port 47921 --data /tmp/unibox-dev
```

Open `http://127.0.0.1:47921/` and add any address with any password (`wrong` is rejected).

- `UNIBOX_UI_DIR` serves the interface from disk, so HTML/CSS/JS edits need no rebuild.
- Use a port other than 47821: WSL forwards its localhost ports to Windows, where the
  installed app wants that one.
- `FAKE_ROUTINE=3000` in the fake server's environment makes a long inbox.
- `tests/fake_claude.py` is a scripted stand-in for the Claude API, for trying the assistant
  without a key: run it and set the assistant's endpoint to `http://127.0.0.1:1144`.

## Layout

| Path | What |
| --- | --- |
| `src/main.rs` | HTTP API, security checks, the window and taskbar badge |
| `src/imap.rs` | Minimal IMAP client with Gmail's `X-GM-*` extensions and IDLE |
| `src/sync.rs` | Inbox sync, conversation fill-in from All Mail, write-back of actions |
| `src/mime.rs` | Message parsing, HTML sanitising, attachments |
| `src/attachments.rs` | Attachments for the assistants: text out of PDFs and text files, PDF pages and pictures sized for a model, saving into Downloads |
| `src/trust.rs` | Sender verification from Gmail's authentication results |
| `src/facts.rs` | Person or machine, unsubscribe, group senders, events and booking cards |
| `src/db.rs` | SQLite schema and queries |
| `src/secrets.rs` | Passwords and keys in the Windows Credential Manager |
| `src/agent.rs` | The assistant: model loop, tools, draft building |
| `src/doctor.rs` | The doctor: the activity record, the checks and disk use |
| `src/notify.rs` | Windows notifications (toasts): what new mail shows, and the AppUserModelID that names Unibox in them |
| `src/mcp.rs` | The same tools for other assistants, over MCP |
| `ui/` | The interface (plain HTML/CSS/JS, embedded in the binary); `i18n.js` holds the translations |
| `tests/` | The pretend Gmail and Claude servers |
| `DESIGN.md` | The design system: principles, tokens, components, and the checklist for interface changes |
| `DEVELOPING.md` | How to build, push and install: what works from WSL, Windows and a cloud container |
