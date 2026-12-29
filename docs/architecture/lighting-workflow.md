# Trying lighting without losing a draft

The first workflow targets one scroll wheel on a wired Pulsefire Haste 2.
Run `cargo run --locked -p openrustygb --example offline_preview` to try it
without a mouse. In this build, playback stays on screen and named profiles
last until you close the window.

## An editing session

1. Start in **Lighting**. Pick an effect, change the color, then drag the
   brightness control. A drag counts as one edit when you release it.
2. Press **Ctrl+B** to see the starting lighting. This is the last profile you
   loaded or saved, or the initial editor settings. The app does not read the
   wheel's current color. Press **Esc** or **Ctrl+B** to return to the draft.
3. **Ctrl+Z** undoes the last edit. **Ctrl+Shift+Z** redoes it. History keeps
   up to 64 edits in this window. Undoing a load recovers the previous colors
   without changing a saved file or playing a hardware preview.
4. **Ctrl+S** opens **Profiles** with the name field focused. Saving always
   creates a new name. Search with **Ctrl+F** and press **Enter** if there is
   one match. The small strips show one effect cycle at the saved brightness.
   Use **Reload** to pick up changes made outside the app.

Use Command instead of Ctrl on macOS. In the desktop app, an explicit
three-second preview is the only action in this editor that sends lighting.
Comparing disables that action. Returning to the draft restores it if the
device and settings are eligible.

## What informed the design

These are published workflows. We have not timed all six applications on the
same hardware. The comparison here concerns lighting only.

| Reference | What it informed |
| --- | --- |
| [HyperX NGENUITY](https://hyperx.com/pages/ngenuity) | Make lighting recognizable when switching profiles. |
| [ASUS Aura Creator and Armoury Crate](https://servers.asus.com/support/faq/detail/1050482) | Show where an effect runs and how it changes over time. |
| [Razer Synapse 4](https://www.razer.com/synapse-4) | Offer quick starting points alongside precise controls. |
| [Corsair iCUE](https://help.corsair.com/hc/en-us/articles/360045171512-iCUE-How-to-Set-up-device-lighting-in-CORSAIR-iCUE) | Keep effect choice and color editing close together. |
| [Wootility](https://wooting.io/uwu) | Let users switch between reusable lighting setups. |
| [SteelSeries GG](https://support.steelseries.com/hc/en-us/articles/6586464589069-RGB-settings-on-your-device-Adjusting-and-Customizing) | Give immediate visual feedback while editing. |

Layer compositing, automatic game switching and synchronized playback on
multiple devices are outside this editor's current capabilities. The layouts
under **Devices** are reference views. They do not grant control of those devices.
