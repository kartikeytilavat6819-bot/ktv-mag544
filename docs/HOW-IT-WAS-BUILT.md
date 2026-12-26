# How it was built

From a provider's web page to glass drawn on a graphics chip nobody was using. All numbers were measured on one box and one TV.

## What the screen looked like, stage by stage

| When | What was on the TV | Drawn by |
|---|---|---|
| Before | The provider's own portal (Ministra, also called Stalker, 5.6.10): a web page made for 1280 × 720, stretched to a 4K TV. The owner called it "a very old interface". | Browser |
| 27 Oct 2026, morning | A first own start page: a nature photo, a clock, Continue Watching and a dock with Live TV, Movies and Series. | Browser |
| 27 Oct, midday | Home with a large picture and rows of posters, a two-hour TV guide, search, channel numbers, at 1920 × 1080. All animation taken out, because it lagged. | Browser |
| 26 Dec, night | The same layout, now moving: a drop of glass slides between the buttons and pages fade into each other. The selected item was still a solid white block. | Graphics chip |
| 26 Dec, day | Real glass: selected items, rows, guide cells and buttons are clear glass with lit edges, and backgrounds keep the colours of the picture. | Graphics chip, straight to the display |

The first row and the last row, side by side:

![The original portal and today](pictures/before-after.jpg)

*The left side is not a photo of the TV: the screenshot from October was not kept. It is the portal's own page, with its own pictures and its standard theme, running in Chromium on a PC
and fed a made-up catalogue. The menu entries are the software's defaults; the provider's own choice may have been different. The empty boxes play the channel on a real box.*

What changed between those two columns:

1. **Finding a film:** a list of names with one poster at a time became a wall of posters.
2. **Home:** a menu you had to walk through became a page that starts with what you were watching.
3. **Live TV:** what is on now is written on every channel, not only on the selected one.
4. **Remote:** a bar of four coloured buttons and two side panels became one menu at the top, used with the arrow keys.
5. **Sharpness:** drawn at 1920 × 1080 in place of 1280 × 720.

And the last browser version next to today:

![The browser version and today](pictures/browser-vs-chip.jpg)

*Made-up catalogue, free photos, drawn on a PC: on the left the page draws itself in Chromium, on the right `ktv-ui` does it.*

What changed between those two columns:

1. **Selected item:** a white block became clear, bright glass with white letters.
2. **Rows, guide cells, buttons:** flat dark boxes became glass with light on their edges.
3. **Background:** it faded to black; now it keeps the picture's colours, because glass needs something behind it to bend.
4. **Movement:** none before; now 60 pictures a second.
5. **Positions:** the same on purpose, so nobody had to learn a new remote.

## How the graphics chip was found

**Clue 1, 27 October, and we walked past it.** The first screenshot of the box came back black. The picture was not in the usual place (`/dev/fb0`),
because this box puts it together with a newer system, and `/dev/dri` had a `card0` and a `renderD128`. A render node means there is a graphics chip.
It was used to write a small screenshot tool, and nothing else.

**A wrong turn the same day.** Slides and zooms on the page ran at 23 to 31 pictures a second, and each key press took 390 to 590 ms. Taking all
animation out brought that to about 30 to 96 ms. The note written that day said "no GPU compositing, keep the UI animation-free". True for the
browser, wrong for the box, and it stood for two months.

**Clue 2, 26 December, just before 1 am.** The question was whether it could move like an Apple TV. Looking again:

- `/dev/mali0` exists. That is the driver of an ARM Mali chip.
- `libEGL`, `libGLESv2` and `libwayland-client` are installed: everything a program needs to draw on it.
- The browser has the chip open too. But its program file never mentions the switches for drawing pages with it, so it paints a page with the
  processor and only uses the chip to show the finished sheet.

**The name.** The driver says it itself:

```
$ cat /sys/class/misc/mali0/device/gpuinfo
Mali-G31 ...
```

The maker's datasheet fills in the rest: Amlogic S905Y4, four Cortex-A35 cores at 2 GHz, Mali-G31 at up to 850 MHz, 1 GB of memory.

**The proof.** A small Rust program opened its own window next to the browser and drew one screen. First run: 52 pictures, 4 of them late, the worst
80 ms, with 22 MB of memory. Not smooth yet, but the chip did it. That program became `ktv-ui`.

## Making it smooth

A picture has to be ready every 16.7 ms.

1. **A steady beat.** The window system's timer wobbled. The display driver offers the real refresh signal (`DRM_IOCTL_WAIT_VBLANK`), so ktv-ui follows that.
2. **A chip that was asleep.** It only speeds up after the first pictures are late. ktv-ui raises its lowest speed while something moves and lowers it after.
3. **A 40 ms trap.** The browser sends a request in two parts and waits for Linux to confirm the first, which Linux likes to do 40 ms late. One socket option fixes it.
4. **Cheaper glass.** The first real glass was too slow. Now the colours of the glass are worked out once on a small blurred copy, straight edges are
   worked out per corner, and only round corners run the full formula. Time on the chip per picture:

| Screen | First glass | Now |
|---|---|---|
| Guide | 15 ms | 9 ms |
| Live TV | 15 ms | 8 ms |
| Episode list | 15 ms | 7 ms |
| Search | 14 ms | 11 ms |

## The hidden 80 ms

Key to picture was thought to be 36 ms. That number stopped when ktv-ui had finished drawing, not when the TV got the picture.

So a small probe (`ktv-ui/test/lag.c`) presses a key where the remote's receiver delivers it, and watches the memory the display really reads.
The truth: **about 100 ms**. Most of it was lost in the box's window system, which passes a picture through its own timers.

- The display hardware has a second layer for screens, **plane 38, that nothing used**.
- Only the window system may send pictures to the display, so ktv-ui can't use that layer alone.
- `ktv-lane` is a library of about 55 lines loaded into the window system. Whenever that sends its picture out, ktv-ui's newest one goes along on plane 38.
- One more surprise: the display driver takes nothing new in the last 3 ms before a refresh. Sending 3.5 ms before missed it, 5.5 ms made it.

Result: **102 to 22 ms on Home, 101 to 26 ms in the Guide.** If ktv-ui dies, the window system's own picture shows again. If the window system starts
more than three times, it starts without the library.

## Channels and films

- **Channels, 2.3 to 1.0 s:** the player opened three new connections for every change. `ktv-live` keeps one open, starts on the key press, and
  fetches the first piece in parts.
- **Films that froze:** about a quarter of the titles come as a list of 6-second pieces. One such piece took 12 to 13 seconds over one connection, so a
  freeze was certain. Six connections together were about 15 times faster than playing needs. Now 4 to 5 minutes lie ready in memory, and films played
  on through two minutes with the internet cut.

## Mistakes worth sharing

- "0 late pictures" was claimed for the first version. The test never opened the episode list, which did stutter.
- "36 ms" was measured at the wrong end, see above.
- A trick of skipping one refresh to catch up made it worse and was thrown out.
- Test pictures once ran over the TV while somebody had just switched it on. The tests now refuse to start while the box is on.

## Not known

- Whether it installs cleanly on a second box.
- How it runs on other models. Plane number, timing and chip are those of the MAG544w3.
