# The libraries GPUI opens with dlopen at runtime. Linking alone does not find
# them, so the packages put them on the rpath and the dev shell on the library
# path.
{
  libglvnd,
  libx11,
  libxcb,
  libxkbcommon,
  vulkan-loader,
  wayland,
}:

[
  libglvnd
  libx11
  libxcb
  libxkbcommon
  vulkan-loader
  wayland
]
