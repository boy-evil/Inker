# LinkEcho 2.0

[简体中文](README.md) · English

LinkEcho is a shortcut icon editor for Windows x64. Give a group of shortcuts matching corners and backgrounds, assign icons by filename, or export a multi-size ICO. Replacing an icon changes only the icon reference in the `.lnk` file. The target application and its launch arguments stay intact.

## Change your first icon

Copy the standalone `LinkEcho-Slint-x64.exe` to your PC and double-click it. Approve the Windows administrator prompt to start the app. Canceling the prompt exits the app. If you have the source code, follow the [build instructions](#build-from-source) first.

1. Open **Shortcuts**. The list starts on **Desktop**. You can also choose **Start menu**, **Startup**, or **Other folder…**. The three system locations include both personal and shared shortcuts.
2. Search by name in the upper right and click a row to preview its icon. The folder button in the preview opens the folder containing the shortcut.
3. Choose **Customize icon** to edit the current icon or **Change** to pick a different image.
4. Adjust the design and choose **Replace icon** to update the shortcut. To export a file without changing the shortcut, choose **Save as ICO**.

> **Keep the icon folder.** Shortcuts point directly to ICO files in `%LOCALAPPDATA%\LinkEcho\Icons`. Deleting an active ICO can break the shortcut’s icon. Open the folder from **Tools** → **Icon folder**.

## Create an icon

In **Editor**, choose **Pick shortcut** or **Pick image**. You can also drop a single image or one or more `.lnk` files onto the window. If Windows Explorer blocks drag and drop, use the picker buttons. When you start with an image, **Replace icon** prompts you to select a target shortcut.

Supported sources include ICO, PNG, SVG, BMP, WebP, TIFF (`.tif` or `.tiff`), and EXE. LinkEcho reads icons from EXE files without modifying them.

| Area | What you can do |
| --- | --- |
| Preview | Switch between **Light** and **Dark** to inspect transparent edges. The preview color stays out of the exported icon. |
| Icon | Adjust the size and corner radius. Reduce the size to reveal more of the background. |
| Background | Choose **None**, **Solid**, **Linear**, or **Radial**. Pick a preset or enter a six-digit HEX color such as `#4578F2`. Adjust size, corners, opacity, and the angle of a linear gradient. |
| Transform | Rotate the image or shift it horizontally and vertically. The canvas clips anything outside its edges. |

**Reset** restores the default adjustments while keeping your image. **Start over** clears the image and target shortcuts. **Save as ICO** creates one file containing 16, 32, 48, 64, 128, and 256 pixel icons.

## Change multiple shortcuts

**Clicking a row only changes the preview.** Use the circle on the right of each row to check items. **Match icons** and **Restore icons** use checked items first. With nothing checked, they use all results that pass the current filters. Switching folders, changing the search or filters, and refreshing the list clear the checkmarks. Review the count and examples before confirming.

### Apply one style to several icons

Check several shortcuts and choose **Edit together**. The editor previews the first item. Adjust the style and choose **Apply to selection** to apply the same edits while keeping each shortcut’s own image. Picking or dropping a new image in the editor gives every selected shortcut that image.

### Match icons by name

Choose **Match icons** and select a folder of images. LinkEcho reads only the top level of that folder and ignores filename extensions and letter case when matching.

| Shortcut | Available files | Result |
| --- | --- | --- |
| `Mail.lnk` | `Mail.png`, `Mail Blue.ico` | The exact match `Mail.png` wins |
| `Mail.lnk` | `Mail Blue.ico` | Used when partial matching is on |
| `Mail.lnk` | `Mail.png`, `Mail.ico` | Skipped because two files match exactly |

If there is no exact match, LinkEcho checks whether one name contains the other. This option is on by default and can be disabled in **Settings**. LinkEcho skips shortcuts with no match or a tie at the same priority.

## Restore icons

- **One shortcut** — Click its row and choose **Restore** in the preview. A matching record restores the icon from before the first edit. Without a record, LinkEcho clears the custom reference and uses the system default. This also applies to icons set by other tools.
- **Multiple shortcuts** — Choose **Modified** to see shortcuts managed by LinkEcho in the current folder. Choose **Restore icons** and confirm. Batch restore only affects LinkEcho-managed icons within the current selection or filtered results.

Each generated ICO has a matching JSON file that records the shortcut path, original icon path, and resource index. **The JSON file does not contain the original image.** Keep the original icon file, the generated ICO, and its JSON file. LinkEcho checks the shortcut path against the record, so restore the icon before moving or renaming the shortcut.

## Tools and settings

- **App shortcuts** — Open **Tools**, choose **Load apps**, and search for an installed app, including UWP apps. Choose **Create** and pick a destination folder. If a file with that name already exists, choose another location.
- **Shortcut arrows** — In **Tools**, choose **Hide arrows** or **Show arrows**. This change requires administrator rights, affects all users, and takes effect after you sign out and back in. Hiding arrows writes `%WINDIR%\LinkEcho-transparent.ico` and updates the Windows registry. LinkEcho leaves another tool’s arrow customization in place.
- **Appearance and language** — In **Settings**, choose **Light**, **Dark**, or **System**, and select Simplified Chinese or English. The upper-right button also switches themes. Theme and language choices last for the current session. System dialogs use the Windows display language. The matching preference persists in `%LOCALAPPDATA%\LinkEcho\match-mode.txt`.
- **Navigation** — The sidebar collapses in narrow windows. Press `F5` to refresh **Shortcuts** or `Esc` to return from another page. **Help** in the sidebar covers common tasks.

## Build from source

LinkEcho uses Rust and Slint. On Windows x64, install the Rust MSVC toolchain, Visual Studio C++ Build Tools, the Windows SDK, and PowerShell 7. Run these commands from the project root.

```powershell
cargo test --locked
./packaging/single-file.ps1
```

The default output is `target/LinkEcho-Slint-x64.exe`. Once dependencies are cached, pass `-Offline` to the [packaging script](packaging/single-file.ps1) for an offline build. The script verifies the x64 architecture and checks that the copy matches the compiled binary.

App icon by [Freepik](https://www.flaticon.com/authors/freepik).
