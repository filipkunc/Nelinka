"""Capture a test-owned X11 window without relying on ImageMagick's X11 delegate."""
import ctypes as c
import subprocess
from PIL import Image


def capture(window, path):
    values = dict(line.split('=', 1) for line in subprocess.check_output(
        ['xdotool', 'getwindowgeometry', '--shell', str(window)], text=True
    ).splitlines() if '=' in line)
    width, height = int(values['WIDTH']), int(values['HEIGHT'])
    class XImage(c.Structure):
        _fields_ = [('width', c.c_int), ('height', c.c_int), ('xoffset', c.c_int),
                    ('format', c.c_int), ('data', c.c_void_p), ('byte_order', c.c_int),
                    ('bitmap_unit', c.c_int), ('bitmap_bit_order', c.c_int),
                    ('bitmap_pad', c.c_int), ('depth', c.c_int),
                    ('bytes_per_line', c.c_int), ('bits_per_pixel', c.c_int),
                    ('red_mask', c.c_ulong), ('green_mask', c.c_ulong), ('blue_mask', c.c_ulong)]
    x11 = c.CDLL('libX11.so.6')
    x11.XOpenDisplay.restype = c.c_void_p
    x11.XGetImage.argtypes = [c.c_void_p, c.c_ulong, c.c_int, c.c_int, c.c_uint, c.c_uint, c.c_ulong, c.c_int]
    x11.XGetImage.restype = c.POINTER(XImage)
    x11.XDestroyImage.argtypes = [c.POINTER(XImage)]
    x11.XCloseDisplay.argtypes = [c.c_void_p]
    display = x11.XOpenDisplay(None)
    if not display:
        raise RuntimeError('X11 display unavailable')
    image = x11.XGetImage(display, int(window), 0, 0, width, height, c.c_ulong(-1).value, 2)
    try:
        if not image:
            raise RuntimeError('Cannot capture test window')
        info = image.contents
        assert (info.bits_per_pixel, info.byte_order, info.red_mask, info.green_mask, info.blue_mask) == (32, 0, 0xff0000, 0xff00, 0xff)
        raw = c.string_at(info.data, info.bytes_per_line * height)
        Image.frombytes('RGB', (width, height), raw, 'raw', 'BGRX', info.bytes_per_line, 1).save(path)
    finally:
        if image:
            x11.XDestroyImage(image)
        x11.XCloseDisplay(display)
