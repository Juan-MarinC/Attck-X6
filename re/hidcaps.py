# Lista las colecciones HID del mouse (solo lectura): usage page, usage y tamaños de reports.
import ctypes as C
from ctypes import wintypes as W

hid, sa, k32 = C.WinDLL("hid"), C.WinDLL("setupapi"), C.WinDLL("kernel32", use_last_error=True)

class GUID(C.Structure):
    _fields_ = [("a", W.DWORD), ("b", W.WORD), ("c", W.WORD), ("d", C.c_ubyte * 8)]
class IFD(C.Structure):
    _fields_ = [("cbSize", W.DWORD), ("g", GUID), ("f", W.DWORD), ("r", C.c_void_p)]
class CAPS(C.Structure):
    _fields_ = [("Usage", W.USHORT), ("UsagePage", W.USHORT), ("In", W.USHORT), ("Out", W.USHORT),
                ("Feat", W.USHORT), ("_r", W.USHORT * 17), ("_n", W.USHORT * 10)]
class ATTR(C.Structure):
    _fields_ = [("Size", W.ULONG), ("VID", W.USHORT), ("PID", W.USHORT), ("Ver", W.USHORT)]

sa.SetupDiGetClassDevsW.restype = C.c_void_p
sa.SetupDiEnumDeviceInterfaces.argtypes = [C.c_void_p, C.c_void_p, C.POINTER(GUID), W.DWORD, C.POINTER(IFD)]
sa.SetupDiGetDeviceInterfaceDetailW.argtypes = [C.c_void_p, C.POINTER(IFD), C.c_void_p, W.DWORD, C.POINTER(W.DWORD), C.c_void_p]
k32.CreateFileW.restype = W.HANDLE
hid.HidD_GetPreparsedData.argtypes = [W.HANDLE, C.POINTER(C.c_void_p)]
hid.HidP_GetCaps.argtypes = [C.c_void_p, C.POINTER(CAPS)]
hid.HidD_FreePreparsedData.argtypes = [C.c_void_p]

g = GUID(); hid.HidD_GetHidGuid(C.byref(g))
h = sa.SetupDiGetClassDevsW(C.byref(g), None, None, 0x12)
i = 0
while True:
    ifd = IFD(); ifd.cbSize = C.sizeof(IFD)
    if not sa.SetupDiEnumDeviceInterfaces(h, None, C.byref(g), i, C.byref(ifd)):
        break
    i += 1
    n = W.DWORD(); sa.SetupDiGetDeviceInterfaceDetailW(h, C.byref(ifd), None, 0, C.byref(n), None)
    buf = C.create_string_buffer(n.value); C.cast(buf, C.POINTER(W.DWORD))[0] = 8  # cbSize x64
    sa.SetupDiGetDeviceInterfaceDetailW(h, C.byref(ifd), buf, n, None, None)
    path = C.wstring_at(C.addressof(buf) + 4)
    if "vid_1d57&pid_fa60" not in path.lower():
        continue
    fh = k32.CreateFileW(path, 0, 3, None, 3, 0, None)  # acceso 0 = solo consulta
    pp = C.c_void_p(); caps = CAPS()
    if hid.HidD_GetPreparsedData(fh, C.byref(pp)):
        hid.HidP_GetCaps(pp, C.byref(caps)); hid.HidD_FreePreparsedData(pp)
        print(f"{path.split('#')[1]:<22} page=0x{caps.UsagePage:04X} usage=0x{caps.Usage:02X} in={caps.In} out={caps.Out} feat={caps.Feat}")
    k32.CloseHandle(fh)
