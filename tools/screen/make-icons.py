"""Turns icons of the Lucide set (ISC licence) into crates/screen/src/icons.txt.

Usage: make-icons.py FOLDER_OF_THE_NPM_PACKAGE_lucide-static
Needs: pip install fonttools

Every line is a name and a path of M, L, C, Q and Z with absolute places on a
square of 24, which is all that the app has to understand.
"""
import pathlib
import sys
import xml.etree.ElementTree as tree

from fontTools.pens.recordingPen import RecordingPen
from fontTools.svgLib.path import SVGPath, parse_path
from fontTools.svgLib.path.shapes import PathBuilder

ICONS = """
gamepad-2 mouse-pointer-2 mouse-pointer-click target sparkles settings-2 sliders-horizontal mic mic-off power
sun moon monitor contrast keyboard move volume-2 volume-1 volume-x play pause skip-forward skip-back camera
app-window layout-grid chart-column wand-sparkles zap hand presentation vibrate battery battery-low battery-charging
bluetooth cable x check chevron-right chevron-left chevron-down corner-down-left arrow-left arrow-right arrow-up
arrow-down undo-2 redo-2 copy clipboard-paste clipboard-list scissors search smile rotate-ccw star trophy flame
timer folder-open file-text info triangle-alert circle-check circle-x pointer layers square music tv lock trash-2
delete plus minus radar waves gauge brain graduation-cap rocket joystick wind picture-in-picture-2 shield-check
maximize minimize refresh-cw house space globe film clapperboard square-stack panels-top-left lightbulb
hand-grab circle-help grip activity audio-lines move-diagonal-2 scan-search monitor-up mouse circle-dot
option command chevron-up book-open eye chevrons-up chevrons-down app-window-mac list-video pencil log-in message-circle bug heart
""".split()

SVG = "{http://www.w3.org/2000/svg}"
package = pathlib.Path(sys.argv[1])
lines = []
for name in ICONS:
    root = tree.parse(package / "icons" / f"{name}.svg").getroot()
    pen = RecordingPen()
    builder = PathBuilder()
    for element in root:
        if element.tag == f"{SVG}path":
            builder.paths.append(element.get("d"))
            builder.transforms.append(None)
        elif element.tag == f"{SVG}line":
            x1, y1, x2, y2 = (element.get(k) for k in ("x1", "y1", "x2", "y2"))
            builder.paths.append(f"M{x1} {y1}L{x2} {y2}")
            builder.transforms.append(None)
        else:
            builder.add_path_from_element(element)
    for path in builder.paths:
        parse_path(path, pen)
    out = []
    for what, points in pen.value:
        letter = {"moveTo": "M", "lineTo": "L", "curveTo": "C", "qCurveTo": "Q", "closePath": "Z", "endPath": ""}[what]
        numbers = " ".join(f"{round(v, 2):g}" for point in points for v in point)
        if letter:
            out.append(f"{letter}{numbers}")
    lines.append(f"{name} {' '.join(out)}")
target = pathlib.Path(__file__).parents[2] / "crates/screen/src/icons.txt"
target.write_text("\n".join(lines) + "\n")
print(len(lines), "icons,", target.stat().st_size, "bytes")
