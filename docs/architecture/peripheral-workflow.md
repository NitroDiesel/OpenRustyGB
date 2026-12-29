# Peripheral editor

The Devices page is a wired Pulsefire Haste 2 editor. It remains available
offline. Inventory lists HID products separately. A driver label can fill in
a generic USB name, but only the lighting path selects a hardware endpoint.
That path requires a unique match and a fresh identity check before the
[three-second preview](lighting-workflow.md).

## Working with a draft

Performance uses a logarithmic scale. Select a stage below the scale to
edit it even when two stages have the same DPI. Arrow keys change the
focused slider by 50 DPI, Page Up and Page Down by 500. Home and End select
the limits. The editor allows one to five stages from 200 to 26,000 DPI.
Five is the editor's capacity. The report diagram illustrates the chosen
interval over eight milliseconds. It does not measure USB traffic.

The [wired mouse specifications](https://uk.hyperx.com/products/hyperx-pulsefire-haste-2-gaming-mouse)
give the sensor and polling ceilings. The increments and available rates
follow the wired model's NGENUITY configuration. They do not establish
support for writing settings or for wireless variants.

Buttons uses a fixed list of assignments. Test shows the action and can
change the active stage in the draft. It never runs a macro, sends a key
or changes system settings. Use the on-screen DPI button to simulate a
press that the operating system does not deliver.

Inventory's Input check uses window events. It displays held keys while
the test area has focus and counts mouse events inside the area. It keeps
no typing history. The operating system can intercept shortcuts and combine
events from multiple devices. Leaving Input check resets the test.

## Local profiles

`save-mouse-profile NAME FROM_PROFILE DPI_LIST ACTIVE_STAGE HZ [BUTTON=ACTION ...]`
creates a new profile from existing lighting. The CLI uses one-based stage
and button numbers. Rates are 125, 250, 500, 1000, 2000, 4000 and 8000 Hz.
Use `show-mouse-profile NAME` to inspect the result.

Button 1 is reserved for primary click. Buttons 2 through 6 are right click,
wheel click, forward, back and DPI. Available actions are `secondary`,
`middle`, `forward`, `back`, `cycle_dpi`, `dpi_up`, `dpi_down`, `copy`,
`paste`, `undo`, `redo`, `play_pause`, `mute` and `disabled`.

The optional `openrustygb.pulsefire_haste_2_wired` object in a v6 profile
stores `version` 1, five `dpi` values including unused slots, `count`,
zero-based `active`, `polling_hz` and six `bindings`. The reader validates all
slots and the primary click before accepting the draft. Loading a file
without this object keeps the current mouse setup. The offline example uses
an in-memory store. The production app saves new local files and never
applies settings to hardware on load.
