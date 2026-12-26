# For the AI agent: put this home screen on the owner's box

The owner has a TV box and wants this on it. It has run on one model, the MAG544w3. Yours may be different, so **look first, decide what fits that box,
then adapt the code**. The technical choices are yours. The owner decides about everything in "Ask first".

## Rules

**Ask first, every time:** the first change on the box, anything that restarts the screen or the box (somebody may be watching), changing the start page.

**Never:**
- Write firmware, bootloader or system partitions. Files in the user partition, services and the start page setting are enough.
- Break into a locked box, copy protected video, or sign in as another box. Work with access the owner already has, on their own box and their own subscription.
- Put the provider's address, passwords, serial or MAC numbers, or screenshots of the provider's catalogue into a commit or an issue.

**Always:**
- Save a setting before you change it. Write the way back and try it before this becomes the start page.
- Keep the box usable when your part dies. Here every program has a fallback; keep it like that.
- Say "works" only for what you saw or measured on the box. A program that has finished drawing is not a picture on the TV.

## 1. Look

`ssh root@<box> sh -s < tools/look.sh`, or `python tools/stb.py run tools/look.sh` with `KTV_BOX` and `KTV_PASS` set. It only reads.
Ask the owner: which box, which subscription (Stalker/Ministra, M3U, Xtream), what annoys them most.

"No graphics chip" is a claim to prove, not to assume. This project believed it for two months because the browser didn't use the chip.

## 2. Decide

| What you found | What fits |
|---|---|
| Infomir MAG, SSH as root, a chip in `/dev`, EGL + GLES 2 + Wayland | Everything. Follow "Install on a MAG544w3" in the README, then go through the table below. |
| Infomir MAG, SSH as root, no usable chip or no Wayland | Only the page (`home-screen-source`); it draws itself. Check its CSS in that older browser first. Add `ktv-stream` and `ktv-live` if memory allows. |
| Another Linux box with root (Enigma2, Raspberry Pi, a mini PC) | `ktv-ui` can draw there. New work: something in place of the box's player and remote (see `gSTB` below), and the keys. |
| Android TV, Fire TV, Samsung, LG | None of these programs run there. It would be a new app that reuses the page's layout. Say so, and ask if the owner wants that. |
| No SSH, no way to add files | Say so and stop, or offer what the box's own settings allow. |

Another subscription than Stalker/Ministra: `home-screen-source/js/api.js` is the only file that talks to the provider. Write that one again, keep its functions.

If less is enough, do less. The page alone is already a new home screen.

## 3. What is tied to the MAG544w3

| Where | What | On another box |
|---|---|---|
| `*/build.sh` | 32-bit ARM, glibc 2.31, Cortex-A35; `ktv-stream` is 64-bit, static | Take the target from "C library" and "Processor" in the look |
| `ktv-ui/src/gpu.rs`, `mod win` | A Wayland window through `wl_shell`, 1920 × 1080 | Newer window systems only have `xdg_shell`; without one, draw through DRM/GBM |
| `ktv-ui/src/main.rs`, `clock()` | `/sys/class/mpgpu/min_freq`, Amlogic only | Does nothing if the file is missing. Look for that chip's own setting |
| `ktv-ui/ktv-ui.service` | `XDG_RUNTIME_DIR=/run`, `WAYLAND_DISPLAY=infomir-shell` | "Window system" in the look |
| `ktv-lane` | Goes into the Westeros window system and needs a free display layer; its timing (5.5 ms before a refresh) was measured on one chip | Leave it out first. ktv-ui then takes the normal way. Measure before you try it |
| `home-screen-source/js` | `gSTB`, `stbPlayerManager`: the box's own player, volume, standby, storage. Old JavaScript (ES5) | On a box without them write a stand-in with the same names, for example in front of mpv or GStreamer |
| Everywhere | `/mnt/Userfs`, `/ram/ktv`, `fw_setenv`, systemd | Where that box keeps files, start page and services |
| `ktv-cec.sh` | The box is on HDMI 2 of the TV | Marked in the file |

`ktv-ui` listens on `127.0.0.1:8097` and gets every screen as JSON from the page (`home-screen-source/js/app.js`, search for 8097). `demo/demo.py` shows both without a box.

## 4. Do it in this order, and check each step on the box

1. **Way back:** settings saved, `restore.py` changed for this box, `python restore.py --dry-run` prints the right lines.
2. **Page:** opens on the box, signs in, plays one channel and one film.
3. **`ktv-ui`:** first one still picture on the TV, then count late pictures while things move.
4. **`ktv-stream`, `ktv-live`:** only if films freeze or channels open slowly. Measure before and after.
5. **`ktv-lane`:** last, and only if the remote still feels slow.
6. **Start page:** with the owner's yes. Then a full restart, and try the way back once.

How the first box was done, with the mistakes: [docs/HOW-IT-WAS-BUILT.md](docs/HOW-IT-WAS-BUILT.md).

## 5. Tell the owner, and the next one

Say what works, what doesn't, and what you didn't test. If the owner agrees, open an issue or pull request with the model, the output of `look.sh`
and what you had to change, so the next box is easier.
