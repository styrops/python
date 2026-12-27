"""Runs when Python starts. Files in a cell have no permissions, but much of the
library, such as shutil.copy, expects a function that sets them."""

import os


def chmod(path, mode, *, dir_fd=None, follow_symlinks=True):
    """Does nothing in a cell, except that the file has to be there."""
    os.stat(path)


os.chmod = chmod
