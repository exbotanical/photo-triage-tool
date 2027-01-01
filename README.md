# photo-triage-tool

`photo-triage-tool` organizes a folder of photos and videos for upload to Amazon Photos. A scan takes in every file dropped into an inbox, including Google Takeout ZIP archives, removes byte-identical copies, dates each asset, pairs Live Photos, edits, raw files, and sidecars, flags black, pocket, and blurred shots and very short videos, groups near-duplicates with a proposed keeper, labels each asset's content with a local image model, and proposes events. A local review page shows the proposals for editing. Go then files the kept assets into a dated library, writes their tags into the files, routes videos and sidecars to Amazon's video allowance or to rclone remotes, and stages one folder for Amazon Photos' browser "Upload folder".

Nothing is deleted: rejected assets and copies move to `quarantine/`. A tag write is kept only when ExifTool's hash of the image or video data, and for a JPEG the bytes after the image, are unchanged, and the catalog records each file's hash before and after.

## Install

Prerequisites: [ExifTool](https://exiftool.org), ffmpeg 8.1 or later, whose command line decodes the tiled HEIC images of iPhones, Rust 1.99 or later, Node.js at the version in `web/.nvmrc`, curl, and [rclone](https://rclone.org) for rclone targets.

```bash
scripts/install.bash
```

The script builds the review page, which the binary embeds, installs `photo-triage-tool` with `cargo install`, and downloads the content-tagging model, Google's [SigLIP base patch16-224](https://huggingface.co/google/siglip-base-patch16-224) (Apache-2.0, 813 MB), at a pinned revision into `photo-triage-tool/models/siglip-base-patch16-224` in `$XDG_CACHE_HOME` (default `~/.cache`), checking each file's SHA-256. The model runs on the CPU, and no image leaves the machine.

## Usage

```text
photo-triage-tool init                        Writes the configuration template if none exists, and creates the archive
photo-triage-tool scan [--delete-archives]    Takes in inbox/<owner>/ and organizes it for review; --delete-archives
                                deletes each ZIP once every member extracted and passed its CRC check
photo-triage-tool review [--no-open]          Serves the review page on the listen address and opens it
photo-triage-tool push                        Pushes and stages the filed files that no target had room for, with the
                                targets as configured now
photo-triage-tool find TAG                    Prints the pending and filed assets with a tag from any source; exits 2
                                if none has it
photo-triage-tool verify PATH...              Checks files, folders, or ZIP archives against the library; exits 2 if
                                any file matches no filed file, as filed or as taken in
```

1. Run `photo-triage-tool init`, then drop files into `inbox/<owner>/` in the archive, one folder per person, such as `inbox/A/`. The owner's name, letters and digits, prefixes every file name.
2. Run `photo-triage-tool scan`, then `photo-triage-tool review`.
3. On the page, resolve the duplicate groups and flagged assets, name the events, edit tags, and press Go.
4. In Amazon Photos, select Add, then Upload folder, and choose the folder the page shows; then press Mark uploaded.
5. To check Amazon's copies, download a few days of photos and run `photo-triage-tool verify` on the ZIP.

Every command reads `photo-triage-tool/config.toml` in `$XDG_CONFIG_HOME` (default `~/.config`), or the file that `--config PATH` names. Errors exit with status 1, and usage errors with status 2.

## Configuration

```toml
root = "/path/to/archive"       # default: photo-triage-tool in $XDG_DATA_HOME (~/.local/share)
listen = "127.0.0.1:8341"       # must be a loopback address
time_zone = "Europe/Lisbon"     # dates UTC-stored times when no nearby photo states an offset

[tools]
exiftool = "exiftool"
ffmpeg = "ffmpeg"
rclone = "rclone"
# rclone_config = "/path/to/rclone.conf"

[routing]
live_video = "targets"          # or "amazon": upload Live Photo videos with their photos
motion_photo_copy = true        # also copy each Motion Photo to the targets

[tags]
enabled = true                  # label each asset's content with the local model
# model_dir = "/path/to/model"  # default: photo-triage-tool/models/siglip-base-patch16-224 in $XDG_CACHE_HOME
# labels = ["a dog", "a beach"] # in place of the built-in list of everyday subjects

# Targets fill in order, oldest capture first: videos, then Live Photo videos, sidecars, and
# Motion Photo copies. An amazon target takes only videos and is staged with the photos. A file
# no target has room for stays in the library only until `photo-triage-tool push` finds room.
[[target]]
name = "amazon"
kind = "amazon"
budget = "4.5G"
max_file = "2G"

[[target]]
name = "drive"
kind = "rclone"
remote = "drive:media-archive"
budget = "12G"
```

The `[events]`, `[duds]`, and `[similar]` tables set the event gap and size, the dud thresholds, and the near-duplicate distances; `src/engine/config.rs` lists their keys and defaults.

## Library

```text
library/2024/2024-07-12_Lisbon-trip/20240712-141500_A_IMG_0001.jpg   an event's folder
library/2024/2024-07-20/20240720-091003_B_IMG_4410.HEIC              a day's folder
library/undated/...                                                  dated only by modification time
```

Every file of one asset shares the prefix of its capture time and owner. Tags go into `XMP-dc:Subject`: the asset's tags, its event's name and tags, its place's city, and the names of people in its Takeout sidecar. The model's content labels stay in the catalog, where the review page shows them and `photo-triage-tool find` searches them; an asset keeps a label whose probability is at least 0.001 and at least a fifth of its best label's, at most 5 labels. A capture time or position that only a Takeout sidecar records is also written into the file; camera-written values are never replaced.

## Development

`scripts/check.bash` runs every gate: the page's type check, lint, format check, unit tests with a 90 % line floor, and build, then `cargo fmt --check`, `cargo clippy -- -D warnings`, and the Rust tests with a 90 % line floor through `cargo llvm-cov`. The tests run ExifTool and ffmpeg. `npm --prefix web run dev` serves the page with its API proxied to `photo-triage-tool review`.

## License

MIT together with the No Closed Training Overlay License, Version 1.0 (NCTO-1.0); see `LICENSE` and `LICENSE-NCTO.md`.
