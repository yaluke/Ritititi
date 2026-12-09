# Vendor documentation (local copies)

Third-party documentation for the display hardware, fetched on 2026-12-09. The facts taken from it are
in `../REFERENCE.md` section 7; read that first and open these files for detail.

**Only this index is tracked in git.** The files belong to their publishers and this repository is
public, so `.gitignore` keeps everything else in this folder out (decision D28). In a fresh clone the
folder is empty: fetch a file again from its source URL below.

Sites that refuse a plain `curl` (`www.waveshare.com`) answered with a browser `User-Agent` header.

## `adafruit-3211/` — Adafruit RGB Matrix Bonnet

| File | Source | Notes |
|---|---|---|
| `guide-2021-03-07.pdf` | https://download.kamami.pl/p587206-adafruit-rgb-matrix-bonnet-for-raspberry-pi.pdf | The shop's copy of the Adafruit guide, 26 pages, dated 2021-03-07. Old installer (`rgb-matrix.sh`). |
| `guide-2026-12-09.pdf` | https://learn.adafruit.com/adafruit-rgb-matrix-bonnet-for-raspberry-pi.pdf | The current guide, 34 pages. Use this one. |
| `guide-2026-12-09.md` | https://learn.adafruit.com/adafruit-rgb-matrix-bonnet-for-raspberry-pi.md?view=all | The same guide as Markdown text (searchable). |
| `schematic-rev-b.png` | https://cdn-learn.adafruit.com/assets/assets/000/051/031/original/adafruit_products_schem.png | Schematic, "Matrix Bonnet rev B", 2018-02-02. |
| `fab-print.png` | https://cdn-learn.adafruit.com/assets/assets/000/051/032/original/adafruit_products_fabprint.png | Board outline with dimensions in mm. |
| `pcb/` | https://github.com/adafruit/Adafruit-RGB-Matrix-Bonnet-PCB | EagleCAD `.sch` and `.brd` (XML, readable as text), README, licence (CC BY-SA), board photo. |
| `rgb-matrix.py` | https://github.com/adafruit/Raspberry-Pi-Installer-Scripts/blob/main/rgb-matrix.py | Adafruit's installer, kept to see what it changes on a Pi. **Not to be run on our Pi.** |
| `datasheets/max4864l-max4867.pdf` | http://www.adafruit.com/datasheets/max4864l-max4867.pdf | MAX4866, the over-voltage protection controller (IC3). |
| `datasheets/sn74ahct245.pdf` | https://www.ti.com/lit/ds/symlink/sn74ahct245.pdf | The level shifters (U3, U5). |
| `datasheets/mbr120vlsft1.pdf` | https://www.onsemi.com/pdf/datasheet/mbr120vlsft1-d.pdf | A Schottky of the MBR120 family (D1, the diode that powers the Pi). The exact variant on the board is not stated. |
| `datasheets/aon7401.pdf` | https://www.aosmd.com/pdfs/datasheet/AON7401.pdf | The P-channel FET in the power input (Q2). |

## `waveshare-22100/` — Waveshare RGB-Matrix-P3-64x64

| File | Source | Notes |
|---|---|---|
| `docs-overview.md` | https://docs.waveshare.com/RGB-Matrix-Px-64x64?variant=P3-64x64 | Text extracted from the page: precautions, features, specifications of all five variants. |
| `docs-raspberry-pi.md` | https://docs.waveshare.com/RGB-Matrix-Px-64x64/Raspberry-Pi | Pi 4B and Pi 5 instructions with jumper wires. |
| `docs-resources.md` | https://docs.waveshare.com/RGB-Matrix-Px-64x64/Resources-And-Documents | Links to examples, drawings, community projects. |
| `docs-faq.md` | https://docs.waveshare.com/RGB-Matrix-Px-64x64/FAQ | Four generic answers. |
| `wiki.md` | https://www.waveshare.com/wiki/RGB-Matrix-P3-64x64 | The older wiki page for this panel (text extracted). |
| `images/hub75-pinout.png` | docs page "Raspberry-Pi", image `HUB75-GPIO-define` | Ribbon and input header pinout. Waveshare numbers the pins bottom-up here. |
| `images/header-definition.jpg` | https://www.waveshare.com/w/upload/c/ce/RGB-Matrix-P3-64x64-details05.jpg | Rear view: input, output and power headers with signal names. |
| `images/pi-jumper-wiring.png` | docs page "Raspberry-Pi", image `Rasberry-Pi5-Connect` | Wiring to a Pi without an adapter board (not our setup). |
| `images/polarity-check.png` | docs overview page, image `warning_image` | Measuring the polarity of the DC-jack terminal adapter. |
| `images/dimensions.jpg` | https://www.waveshare.com/img/devkit/accBoard/RGB-Matrix-P3-64x64/RGB-Matrix-P3-64x64-details-size.jpg | 192 × 192 × 14 mm. |
| `images/package-contents.jpg` | …/RGB-Matrix-P3-64x64-details-pack.jpg (same folder) | What is in the box. |
| `RGB-Matrix-P3-64x64-2D.dwg` | https://github.com/waveshareteam/RGB-Matrix-Px-xx/tree/main/hardware/dimensions/RGB-Matrix-Pxx-64x64 | 2D drawing (AutoCAD DWG; needs a DWG viewer). |
| `repo/` | https://github.com/waveshareteam/RGB-Matrix-Px-xx | README and licence (Apache-2.0) of Waveshare's example repository. |

Not downloaded: Waveshare's demo archive (9.4 MB, https://files.waveshare.com/upload/9/9a/RGB-Matrix-P3-64x64-Demo.zip)
and the rest of its GitHub repository. Its `example/Raspberry-Pi` folder is a copy of hzeller's library.

## `hzeller-rpi-rgb-led-matrix/` — the C++ driver library (GPL-2.0)

From https://github.com/hzeller/rpi-rgb-led-matrix, branch `master`, same paths: `README.md`,
`wiring.md`, `adapter/README.md`, `examples-api-use/README.md`, `optimized-kernel/README.md`,
`lib/hardware-mapping.c` (the pin tables behind `adafruit-hat` and the other mappings), `COPYING`.

## `rpi-led-panel/` — the pure-Rust driver crate (GPL-3.0)

From https://github.com/EmbersArc/rpi_led_panel, branch `main`: `README.md`, `Cargo.toml` (version
0.10.0), `LICENSE`.

## Not found

No datasheet for the panel itself, and nothing that names its driver chips. Waveshare publishes only
the pages above. The chip markings on the back of the panel are the way to find out.
