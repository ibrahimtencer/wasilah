import struct, sys, zlib

#writes a simple .icns: a magnifying glass drawn as PNGs at the sizes macOS asks for, behind the icns header
def png(size):
    pixels = []
    center, radius, ring = size * 0.42, size * 0.28, max(2, size * 0.07)
    for y in range(size):
        row = bytearray([0])
        for x in range(size):
            dx, dy = x - center, y - center
            distance = (dx * dx + dy * dy) ** 0.5
            handle = x > center and y > center and abs((x - center) - (y - center)) < ring and x < size * 0.9
            on = abs(distance - radius) < ring or (handle and distance > radius)
            row += bytes((40, 80, 120, 255)) if on else bytes((0, 0, 0, 0))
        pixels.append(bytes(row))
    def chunk(kind, data):
        return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data) & 0xffffffff)
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', size, size, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(b''.join(pixels))) + chunk(b'IEND', b'')

entries = b''.join(kind + struct.pack('>I', len(data) + 8) + data for kind, data in ((b'ic07', png(128)), (b'ic08', png(256)), (b'ic09', png(512))))
open(sys.argv[1], 'wb').write(b'icns' + struct.pack('>I', len(entries) + 8) + entries)
