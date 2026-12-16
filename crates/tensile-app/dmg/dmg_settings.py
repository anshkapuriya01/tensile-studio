# dmgbuild settings for the Tensile Studio disk image. package.sh passes -D app=<path to .app>
# -D icon=<volume .icns>. Finder layout is written straight into the image's .DS_Store, so no Finder scripting runs.
import os

application = defines["app"]  # noqa: F821 (dmgbuild provides `defines`)
appname = os.path.basename(application)

format = "UDZO"           # compressed, read-only
filesystem = "HFS+"
size = None               # dmgbuild sizes the image to fit
files = [application]
symlinks = {"Applications": "/Applications"}
icon = defines.get("icon")  # noqa: F821
badge_icon = None

# Finder draws icon names in black and will not recolor them. The art is white so that black is readable.
background = defines["bg"]  # noqa: F821
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
window_rect = ((200, 140), (640, 400))
default_view = "icon-view"
show_icon_preview = False
include_icon_view_settings = True
include_list_view_settings = False
arrange_by = None
grid_offset = (0, 0)
grid_spacing = 100
label_pos = "bottom"
text_size = 13
icon_size = 128
icon_locations = {appname: (170, 196), "Applications": (470, 196)}
hide_extensions = [appname]
