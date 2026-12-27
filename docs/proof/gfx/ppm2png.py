#!/usr/bin/env python3
"""Convert a P6 PPM screenshot to PNG using only the standard library."""
import sys, struct, zlib

def crc(chunk_type, data):
    return zlib.crc32(chunk_type.encode('ascii') + data) & 0xffffffff

def chunk(chunk_type, data):
    return (struct.pack('>I', len(data)) +
            chunk_type.encode('ascii') +
            data +
            struct.pack('>I', crc(chunk_type, data)))

def ppm_to_png(infile, outfile):
    with open(infile, 'rb') as f:
        magic = f.readline()
        if magic != b'P6\n':
            raise ValueError('not a P6 PPM file')
        dims = f.readline().split()
        width, height = int(dims[0]), int(dims[1])
        maxval = int(f.readline())
        assert maxval == 255
        data = f.read()
    rows = []
    for y in range(height):
        rows.append(b'\x00' + data[y*width*3:(y+1)*width*3])
    raw = b''.join(rows)
    png = b'\x89PNG\r\n\x1a\n'
    ihdr = struct.pack('>IIBBBBB', width, height, 8, 2, 0, 0, 0)  # bitdepth=8, color=2 (RGB)
    png += chunk('IHDR', ihdr)
    compressed = zlib.compress(raw, 9)
    png += chunk('IDAT', compressed)
    png += chunk('IEND', b'')
    with open(outfile, 'wb') as f:
        f.write(png)
    print('wrote', outfile, 'size', len(png))

if __name__ == '__main__':
    if len(sys.argv) != 3:
        print('Usage: {} input.ppm output.png'.format(sys.argv[0]), file=sys.stderr)
        sys.exit(1)
    ppm_to_png(sys.argv[1], sys.argv[2])
