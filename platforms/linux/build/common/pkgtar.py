"""Reproducible package archives shared by the .deb and .ipk builders: a fixed timestamp and a gzip'd GNU tar."""
import gzip
import io
import os
import tarfile

DEFAULT_MTIME = 1760000000


def mtime() -> int:
    """Fixed timestamp for every file: SOURCE_DATE_EPOCH, else a constant."""
    return int(os.environ.get("SOURCE_DATE_EPOCH", DEFAULT_MTIME))


def tar_gz(entries) -> bytes:
    """entries: (name, bytes or None for a directory, mode); GNU format, root owner, sorted by name."""
    bio = io.BytesIO()
    with tarfile.open(fileobj=bio, mode="w", format=tarfile.GNU_FORMAT) as t:
        for name, data, mode in sorted(entries, key=lambda e: e[0]):
            ti = tarfile.TarInfo(name)
            ti.uid = ti.gid = 0
            ti.uname = ti.gname = "root"
            ti.mtime = mtime()
            ti.mode = mode
            ti.size = 0 if data is None else len(data)
            ti.type = tarfile.DIRTYPE if data is None else tarfile.REGTYPE
            t.addfile(ti, None if data is None else io.BytesIO(data))
    out = io.BytesIO()
    with gzip.GzipFile(fileobj=out, mode="wb", mtime=0) as g:
        g.write(bio.getvalue())
    return out.getvalue()
