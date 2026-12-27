# python

Python for the cells of [cellsh](https://github.com/styrops/cellsh). It is
[RustPython](https://github.com/RustPython/RustPython) with its standard library, and a module `cellsh` for what a
cell can do besides files.

    $ cat /warm.py
    #!/usr/bin/env python3
    import cellsh

    celsius = cellsh.get("cell://sensor/temperature")["celsius"]
    print("warm" if celsius > 20 else "cold")

    $ /warm.py
    cold

With cellsh from [`dists`](https://github.com/styrops/dists), it is in each cell already.

## The module `cellsh`

| Function                            | What it does                                                        |
|-------------------------------------|---------------------------------------------------------------------|
| `get(url)`, `delete(url)`           | asks, and gives what came back                                      |
| `put(url, value)`, `post(url, value)` | sends a value as JSON, and gives what came back                   |
| `request(method, url, …)`           | the same with all details: `headers`, `body`, `.status`, `.content` |
| `set(box, value)`                   | says how something is, for other cells that ask                     |
| `take(box)`                         | waits for what another cell sends: `.sender`, `.value`, `.answer()` |
| `run(command)`                      | runs a command line: gives the exit code and the output             |

Decimals are sent with at most 15 digits, since the membrane lets no more through.

| Error             | What it means                                                        |
|-------------------|----------------------------------------------------------------------|
| `PermissionError` | no rule allows it                                                    |
| `ConnectionError` | nobody answered, so **it is not known whether it was done**          |
| `cellsh.Refused`  | the other side said no. It has `.status` and `.reason`               |

## What a script can reach

A cell has files and nothing else, and so has Python in it. There are no sockets and no processes to start, so
`socket`, `urllib` and `subprocess` are there but give errors. The only way out is `cellsh.get` and the like, and
the membrane checks each request with `python.rules` of the cell:

    allow GET cell://sensor/temperature
      reply
        celsius number

    allow PUT cell://pump/power
      body
        percent number 0 to 60
      reply
        ok yes

**The rules are for Python and not for a script.** All Python scripts in the cell may do the same. If a script
sets a machine, give it a cell of its own.

## What is missing

- **Packages.** There is no `pip`, and no `numpy`, `pandas` or `requests`. A package that is only Python works if you
  copy its folder next to the script.
- **`sqlite3`, `ssl` and threads.**
- **Speed.** It is an interpreter: a loop that adds numbers does about 5 million turns in a second.
- **Room.** A program has 64 MiB of memory, of which some 45 are left for data. It is stopped after about half a
  minute of work without waiting for something, such as `time.sleep`.

## Build

It expects the `cellsh` repository next to this one.

    rustup target add wasm32-wasip1
    make build
    make test       # needs `make build` in cellsh before

The file is 27 MB. The first start on a computer takes some seconds, and each one after that 0.04 seconds.

## Licences

This repository has the MIT licence. The program also has in it
[RustPython](licenses/RUSTPYTHON.txt) (MIT) and the standard library of [Python](licenses/PYTHON.txt) (PSF).
