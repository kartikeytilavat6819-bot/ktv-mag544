# K TV: a liquid-glass home screen for the MAG544 set-top box

The Infomir MAG544w3 is a small Linux TV box with 1 GB of memory whose screens are web pages in an old browser. That browser paints with the
main processor, so any animation runs at about 25 pictures a second. The box also has a graphics chip that the browser hardly uses.

This project draws the whole home screen on that chip: four small Rust programs, and a page that stays in charge.

![Before and after](docs/pictures/before-after.jpg)

*Left: Ministra (also called Stalker), the TV provider's original menus, running in a browser on a PC. Right: `ktv-ui`. Both show the same made-up catalogue with free photos. You can draw the right side yourself, see "Try it without the box".*

The focus is a piece of clear glass. While it moves it stretches, and it bends and mirrors the letters it passes over:

![The focus on its way along the menu](docs/pictures/glass-moving.png)

The phone is a remote too. It is a page the box itself serves on your Wi-Fi, so there is nothing to install: open `http://<box>` in the phone's browser
and add it to the home screen. You can look through films and channels on the phone while the TV keeps playing.

![The phone remote: home, films and remote](docs/pictures/phone.jpg)

**The full story, from the first black screenshot to the unused display layer: [docs/HOW-IT-WAS-BUILT.md](docs/HOW-IT-WAS-BUILT.md)**

## Have another box? Let an AI look at it

This is not an app you download. It is code, plus a guide for an AI coding agent: [AGENTS.md](AGENTS.md). The agent looks at your box, decides which
parts fit, and changes the code for it.

1. Get this repo on a computer in the same network as your box: `git clone https://github.com/kartikeytilavat6819-bot/ktv-mag544`
2. Open the folder in Claude Code or another coding agent.
3. Say: *"Read AGENTS.md. I want this home screen on my box. Look first, tell me what is possible, and ask me before you change anything."*

You need a way into the box, normally SSH as root. **So far it has run on one model, the MAG544w3.** On another one the agent has real work to do, and
some boxes will not allow it: locked ones, and Android, Samsung or LG, where it would have to become a new app. If you try, please
[open an issue](https://github.com/kartikeytilavat6819-bot/ktv-mag544/issues) and say how it went.

## Measured on one MAG544w3

| What | Before | Now |
|---|---|---|
| Remote press to new picture on the HDMI cable, Home | 102 ms | 22 ms |
| The same in the Guide | 101 ms | 26 ms |
| Animation | about 25 pictures a second | 60 |
| Late pictures in 4 minutes of random key presses | not measured | 0 of 11,028; in a later run 4 of about 10,900 |
| Changing the channel (typical, same 9 channels) | 2.3 s | 1.0 s |
| Freezes in the first 90 s of one film that comes in pieces | 12 | 0 |
| Jumping 20 minutes ahead in that film | 21 s | 1 to 2.6 s |

"Before" for the two key press rows is this project's own first version on the graphics chip, before `ktv-lane`; the browser was slower still.
Channels and films depend on the provider's servers, so expect other numbers.

## The parts

```
remote -> browser (app.js: decides what to show) -> ktv-ui (draws it on the Mali chip) -> ktv-lane (hands it straight to the display) -> TV
                     |
                     +-> player <- ktv-live / ktv-stream (fetch channels and films ahead over several connections)
```

| Folder | What it is |
|---|---|
| `ktv-ui` | Rust, OpenGL ES 2, no framework. Draws every screen. The page POSTs what changed as JSON to 127.0.0.1:8097. |
| `ktv-lane` | A 6 kB library loaded into the box's window system. Puts ktv-ui's picture on a display layer nobody else uses, so it skips a wait of 4 to 5 screen refreshes. |
| `ktv-live` | Opens TV channels faster; keeps films that come in pieces minutes ahead. |
| `ktv-stream` | Keeps other films minutes ahead, keeps the posters, and serves the phone remote. |
| `home-screen-source` | The page (ES5, for QtWebKit 538), the phone remote, and the scripts that wake the box with the TV. |

If a part stops, the box carries on without it: no ktv-ui = the page draws itself, no ktv-lane = the slow way to the screen, no helper = the player
fetches the film itself.

## Try it without the box

The page with a made-up catalogue, on any computer with Python:

```
pip install playwright pillow && playwright install chromium
python demo/demo.py page out/
```

The glass (Windows only for now, the Linux side of `ktv-ui` expects this box):

```
cd ktv-ui && cargo build --release && cd ..
```

Copy `libEGL.dll`, `libGLESv2.dll` and `d3dcompiler_47.dll` from any Chromium folder into `ktv-ui/target/release`, then `python demo/demo.py engine out/`.

## Install on a MAG544w3

> This replaces the start page of a box as root, and it has been installed on exactly one box: a MAG544w3 with firmware 2.20.05-pub-544, on top of
> earlier versions of itself. A first install by somebody else is untested. Expect to fix something, and do the backup in step 2.

You need a Stalker/Ministra subscription that already works on the box, SSH as root, Rust, Python, Node, and a Bash (Git Bash on Windows).

1. `export KTV_BOX=<address of the box> KTV_PASS=<its root password>`. Infomir documents a default password for public firmware. If it works on
   yours, it works for everybody in your network.
2. Save the box's settings: `python tools/stb.py fw_printenv > fw_env.txt`, and check that the file has a `portal1=` line. `restore.py` needs it.
3. Copy `home-screen-source/js/config.example.js` to `config.js` next to it and fill in your provider's address.
4. Build: `pip install ziglang cargo-zigbuild`, `rustup target add armv7-unknown-linux-gnueabihf aarch64-unknown-linux-musl`, then
   `bash build.sh` in `ktv-ui`, `ktv-lane`, `ktv-live` and `ktv-stream`.
5. `python tools/deploy.py`
6. Make it the start page: `python tools/stb.py "fw_setenv portal1 file:///mnt/Userfs/home/index.html; sync; systemctl --no-block reboot"`

**Undo everything:** `python restore.py` (add `--dry-run` to only see what it would do).

Optional: free keys for TMDB (backgrounds, trending) and Wyzie (subtitles) go into `/mnt/Userfs/data/glasshome-keys.json` on the box as
`{"tmdb": "...", "wyzie": "..."}`.

## Good to know

- **No channels or films are included, and no provider.** It only shows what your own subscription delivers.
- The phone remote (`http://<box>`) has no login. Anybody in your home network can press buttons.
- `ktv-cec.sh` expects the box on HDMI 2 of the TV; the line to change is marked in the file.
- `ktv-lane` uses display plane 38 and the timing of this one chip (Amlogic S905Y4). On another box ktv-ui falls back to the normal way.
- During a film the glass is see-through but doesn't bend the picture: films lie in protected memory, which this project leaves alone.
- Tests: `node tools/check.js`, `check-api.js`, `check-player.js`, `check-taste.js`; `python tools/check-phone.py` for the phone page (needs
  `playwright install webkit`); `build.sh` in each Rust folder runs its own.

## Who wrote this

Claude Code (Anthropic) wrote the code and the measurements' scripts, over a few days, directed and tested on a real TV by the owner of the box.
The lines are dense, because it was written for one living room and not as a library. Issues and pull requests are welcome.

[MIT](LICENSE). Fonts, photos and ideas from others: [CREDITS.md](CREDITS.md).
