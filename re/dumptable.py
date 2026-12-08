# Vuelca la tabla de funciones de botones (VA 0x41d498..0x41d988, entradas de 20 bytes) de X6.exe
import struct, sys
data = open(sys.argv[1], "rb").read()
pe = struct.unpack_from("<I", data, 0x3C)[0]
nsec = struct.unpack_from("<H", data, pe + 6)[0]
optsz = struct.unpack_from("<H", data, pe + 20)[0]
base = struct.unpack_from("<I", data, pe + 24 + 28)[0]
secs = [struct.unpack_from("<8sIIII", data, pe + 24 + optsz + i * 40) for i in range(nsec)]

def off(va):
    rva = va - base
    for _, vsz, vaddr, rsz, raw in secs:
        if vaddr <= rva < vaddr + max(vsz, rsz):
            return raw + rva - vaddr
    raise ValueError(hex(va))

o = off(0x41d498)
for i in range((0x41d988 - 0x41d498) // 20):
    print(i, struct.unpack_from("<5I", data, o + i * 20))
