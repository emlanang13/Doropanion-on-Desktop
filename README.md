# Doropanion on Desktop

**It’s a bird! No, it’s a plane! No, it’s a fat Doro!**

Doroware is a Windows desktop companion [built entirely in Rust](src/). Doro runs across your desktop, rides a scooter, and sits on window title bars.

**[Download Doroware.exe for Windows x64](https://github.com/emlanang13/Doropanion-on-Desktop/releases/latest/download/Doroware.exe)** · [All releases](https://github.com/emlanang13/Doropanion-on-Desktop/releases)

Double-click `Doroware.exe` to start. All artwork is built in, so you can move the file anywhere and run it offline.

![Doro riding a scooter and sitting on a window title bar](doro-sitting.gif)

## Controls

| Action | What happens |
| --- | --- |
| Click Doro | She hops and shows a heart. |
| Hold and drag | Pick her up, move her between monitors, and let go for a landing bounce. |
| Drop her on a title bar | She sits on the top edge and follows the window. |
| Right-click Doro or click the tray icon | Pause, change her size, play the next animation, or quit. |

**Sit on title bars** is on by default. Doro looks for a visible window with enough room above it. If the spot disappears, she gets down. Choose **Sit here** to have her sit anywhere, or pause first to keep her seated.

**Original size** displays the 320 × 288 artwork pixel for pixel, regardless of Windows display scaling.

## Animations

Every 30 seconds of active play, Doro picks an animation and plays it **two or three times in a row**. She plays all 18 before reshuffling. Choose **Play next animation** to skip the wait.

[Animated preview](doro-new.gif) · [All 18 animations and sitting pose](doro-preview.png)

## Build from source

On Windows, install [Rust](https://rustup.rs/) with the MSVC toolchain, Visual Studio Build Tools with C++ support, and the Windows SDK. From the project folder, run:

```powershell
cargo build --release --locked
```

The standalone executable is `target\release\Doroware.exe`.

<details>
<summary>Source and sprite map</summary>

`src/pet.rs` controls movement and timing. `src/titlebar.rs` finds and tracks seats. `src/sprites.rs` scales and mirrors the poses and draws the transparent window.

`assets/doro.png` contains 304 poses in 16 columns and 19 rows, numbered from zero:

- Expressions (0–3), running (4–15), delivery (16–23), dance (24–33), sprint (34–35), screen lick (36–43), grab (44–59), landing (60–63).
- Roll (64–75), empty wallet (76–89), phone (90–93), snack (94–98), tongue (99–105), newspaper (106–111), drink (112–119), rice dumpling (120–121).
- Spin (122–135), cake (136–142), cuddle (143–145), close-up (146–225), top hat (226–287), scooter (288–290), sitting (291–303).

`assets/wallet.frames` stores one pose offset per source frame at 30 fps.

</details>
