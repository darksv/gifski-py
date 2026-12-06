"""gifski: RGBA frames encoded into a GIF on background threads."""

from typing import Literal, final

@final
class Handle:
    """An encoder made by `new_encoder`; the other functions take it. Use it from the thread that made it."""

def new_encoder(
    width: int,
    height: int,
    quality: int = 100,
    fast: bool = False,
    lossy_quality: int | None = None,
    motion_quality: int | None = None,
) -> Handle | None:
    """
    A new encoder of `width` x `height` frames. `quality` (1-100) is the quality of the colours, `fast` encodes
    faster at a lower quality; `lossy_quality` and `motion_quality` (1-100, default: `quality`) allow lossy
    compression and lower the quality of moving parts - both make the file smaller. None when gifski refuses the
    settings (e.g. a too large size).

    :raises ValueError: a quality outside 1-100
    """

def add_frame(handle: Handle, data: bytes, duration: float) -> None:
    """
    The next frame: `width * height` RGBA pixels (4 bytes each), shown for `duration` seconds.

    :raises ValueError: data of another size, or a negative or non-finite duration
    :raises RuntimeError: the encoder was already finished, or the encoding failed
    """

def finish(handle: Handle) -> None:
    """
    No more frames: the encoder finishes the GIF on its own.

    :raises RuntimeError: the encoder was already finished
    """

def get_result(handle: Handle) -> bytes | Literal[False]:
    """
    The encoded GIF once it is ready (after `finish`), False until then.

    :raises RuntimeError: the encoding failed, or the result was already taken
    """

def wait_result(handle: Handle) -> bytes:
    """
    The encoded GIF, waiting for it (after `finish`) without holding the GIL - instead of polling `get_result`.

    :raises RuntimeError: the encoder is not finished, the encoding failed, or the result was already taken
    """
