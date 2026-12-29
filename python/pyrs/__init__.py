# SPDX-License-Identifier: MPL-2.0
"""Portable version of the optional py.rs numeric arrays."""
from array import array
from operator import index

__all__ = ["i64array", "f64array"]


def _zeros(kind, size):
    size = index(size)
    if size < 0:
        raise ValueError("negative array size")
    return array(kind, [0]) * size


def i64array(size):
    """Allocate zero-initialized signed 64-bit integers."""
    return _zeros("q", size)


def f64array(size):
    """Allocate zero-initialized double precision values."""
    return _zeros("d", size)
