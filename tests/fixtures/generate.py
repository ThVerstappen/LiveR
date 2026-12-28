"""Generate all LiveR media fixtures locally. See README.md."""

from pathlib import Path
import subprocess

import imageio_ffmpeg as ffmpeg
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
LONG = HERE.parents[1] / "target" / "fixtures" / "1080p30.mp4"


def gifs():
    first = Image.new("P", (160, 90))
    first.putpalette([0, 0, 0, 255, 0, 0, 0, 0, 255, 0, 255, 0])
    ImageDraw.Draw(first).ellipse((10, 15, 70, 75), fill=1)
    second = first.copy()
    ImageDraw.Draw(second).ellipse((90, 15, 150, 75), fill=2)
    path = HERE / "transparent.gif"
    first.save(
        path, save_all=True, append_images=[second], duration=[40, 120],
        transparency=0, disposal=1, loop=0, optimize=False,
    )
    data = path.read_bytes()
    # Cut inside the compressed data after the first image descriptor.
    (HERE / "truncated.gif").write_bytes(data[:data.index(b"\x2c") + 15])
    (HERE / "late-error.gif").write_bytes(data[:-30])
    first.save(HERE / "zero.gif", duration=0, transparency=0)

    Image.new("L", (1921, 100)).save(HERE / "wide.gif")
    Image.new("L", (1600, 1600)).save(HERE / "large.gif")
    # The compressed image is complete. Only the logical screen has been shrunk.
    wide = (HERE / "wide.gif").read_bytes()
    (HERE / "bad-frame.gif").write_bytes(wide[:6] + b"\x04\x00" + wide[8:])


def video(path, width, height, seconds):
    # Render the counter with Pillow's built-in font so no system font is needed.
    size = (width // 4, height // 6)
    font = ImageFont.load_default(size=height // 8)
    command = [
        ffmpeg.get_ffmpeg_exe(), "-loglevel", "error", "-y",
        "-f", "lavfi", "-i", f"testsrc2=size={width}x{height}:rate=30",
        "-f", "rawvideo", "-pixel_format", "gray", "-video_size", f"{size[0]}x{size[1]}",
        "-framerate", "30", "-i", "pipe:0",
        "-filter_complex", "[0:v]scale=in_color_matrix=bt601:out_color_matrix=bt709[bg];"
        "[bg][1:v]overlay=(W-w)/2:(H-h)/2:shortest=1,"
        "setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709",
        "-an", "-c:v", "libx264", "-profile:v", "baseline", "-pix_fmt", "yuv420p",
        "-g", "30", "-preset", "veryfast", "-threads", "4",
        "-movflags", "+faststart", str(path),
    ]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for n in range(seconds * 30):
            counter = Image.new("L", size)
            ImageDraw.Draw(counter).text(
                (size[0] // 2, size[1] // 2), f"{n:04}", fill=255, font=font, anchor="mm"
            )
            encoder.stdin.write(counter.tobytes())
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode, command)
    assert ffmpeg.count_frames_and_secs(str(path))[0] == seconds * 30


if __name__ == "__main__":
    gifs()
    short = HERE / "short.mp4"
    video(short, 320, 180, 1)
    (HERE / "truncated.mp4").write_bytes(short.read_bytes()[:64])
    (HERE / "invalid.mp4").write_bytes(b"LiveR invalid media\n")
    LONG.parent.mkdir(parents=True, exist_ok=True)
    video(LONG, 1920, 1080, 60)
