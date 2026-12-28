"""The right-click entry on a real Windows: it comes, it works, it goes, and nothing is left. python tests/windows/menu.py PATH-OF-KNOWNFILE.EXE
The entry is started the way Windows does it after a click (ShellExecuteEx with the name of the entry). The window is read and closed again."""
import ctypes, os, shutil, subprocess, sys, tempfile, time, winreg
from ctypes import wintypes as w

EXE = os.path.abspath(sys.argv[1])
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CLASSES = r"Software\Classes"
ENTRY = CLASSES + r"\*\shell\KnownFile"
TITLE = "KnownFile / ملف معروف"
sys.stdout.reconfigure(encoding="utf-8")
user32, shell32 = ctypes.WinDLL("user32", use_last_error=True), ctypes.WinDLL("shell32", use_last_error=True)
user32.FindWindowW.restype = w.HWND
user32.FindWindowW.argtypes = [w.LPCWSTR, w.LPCWSTR]
user32.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
user32.SendMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, ctypes.c_void_p]
user32.IsWindow.argtypes = [w.HWND]
SEEN = ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
user32.EnumChildWindows.argtypes = [w.HWND, SEEN, w.LPARAM]
bad = 0


def check(what, yes, more=""):
    global bad
    if not yes:
        bad += 1
    print("right" if yes else "WRONG", what, "" if yes else more)


def tree(path):
    """Everything below a key, or None if it is not there."""
    try:
        key = winreg.OpenKey(winreg.HKEY_CURRENT_USER, path)
    except FileNotFoundError:
        return None
    with key:
        keys, values, _ = winreg.QueryInfoKey(key)
        names = [winreg.EnumKey(key, i) for i in range(keys)]
        held = sorted(winreg.EnumValue(key, i)[:2] for i in range(values))
    return held, {n: tree(path + "\\" + n) for n in names}


def value(path):
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, path) as key:
        return winreg.QueryValueEx(key, "")[0]


def run(*args):
    return subprocess.run([EXE, *args], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60)


class Execute(ctypes.Structure):
    _fields_ = [("size", w.DWORD), ("mask", w.ULONG), ("owner", w.HWND), ("verb", w.LPCWSTR), ("file", w.LPCWSTR), ("args", w.LPCWSTR), ("folder", w.LPCWSTR), ("show", ctypes.c_int),
                ("app", w.HINSTANCE), ("list", ctypes.c_void_p), ("cls", w.LPCWSTR), ("key", w.HKEY), ("hot", w.DWORD), ("icon", w.HANDLE), ("process", w.HANDLE)]


def click(file):
    """Chooses the entry for a file, waits for the window, gives its text and closes it."""
    call = Execute(verb="KnownFile", file=file, show=1, mask=0x400)  # 0x400: no window of Windows if something is wrong
    call.size = ctypes.sizeof(call)
    if not shell32.ShellExecuteExW(ctypes.byref(call)):
        return "ShellExecuteEx: error %d" % ctypes.get_last_error()
    end = time.time() + 30
    while time.time() < end:
        window = user32.FindWindowW("#32770", TITLE)
        if window:
            time.sleep(0.5)
            texts = []

            def see(child, _):
                text = ctypes.create_unicode_buffer(20000)  # GetWindowText would give nothing: the window belongs to another program
                user32.SendMessageW(child, 0x0D, len(text), text)
                texts.append(text.value)
                return True

            user32.EnumChildWindows(window, SEEN(see), 0)
            user32.PostMessageW(window, 0x10, 0, 0)  # close
            while user32.IsWindow(window) and time.time() < end:
                time.sleep(0.1)
            return "\n".join(texts)
        time.sleep(0.2)
    return "no window after 30 seconds"


before = tree(CLASSES + r"\*")
lab = tempfile.mkdtemp(prefix="knownfile ")
os.environ["KNOWNFILE_TODAY"] = "2026-12-28"
os.environ["KNOWNFILE_LIST"] = "http://127.0.0.1:9/"  # nobody answers there: the window has to say that it has no answer
try:
    for lang, label, headline in [("en", "Which file is this?", "We could not open the list"), ("ar", "أي ملف هذا؟", "لم نستطع فتح القائمة")]:
        done = run("menu", "add", "--lang", lang)
        check("menu add, " + lang, done.returncode == 0, done.stdout.decode("utf-8", "replace"))
        check("the text of the entry", value(ENTRY) == label, value(ENTRY))
        check("the command", value(ENTRY + r"\command") == '"%s" --lang %s --window -- "%%1"' % (EXE, lang), value(ENTRY + r"\command"))
        for name in ["HelloTool-2.4.1-setup.exe", "with space & 100% (1).exe", "برنامج 2.exe"]:
            file = os.path.join(lab, name)
            shutil.copyfile(os.path.join(ROOT, "samples", "files", "01.bin"), file)
            text = click(file)
            check("a click on " + name, headline in text and name in text, text)
    done = run("menu", "remove")
    check("menu remove", done.returncode == 0, done.stdout.decode("utf-8", "replace"))
    after = tree(CLASSES + r"\*")
    check("nothing is left", after == before or (before == ([], {}) and after is None), "%r\n%r" % (before, after))
    check("removing it twice is no mistake", run("menu", "remove").returncode == 0)

    # Neighbours stay: another program's entry, and a value beside ours.
    other = CLASSES + r"\*\shell\KnownFileNeighbour"
    winreg.SetValue(winreg.HKEY_CURRENT_USER, other, winreg.REG_SZ, "neighbour")
    run("menu", "add")
    run("menu", "remove")
    check("the entry of a neighbour stays", value(other) == "neighbour")
    winreg.DeleteKey(winreg.HKEY_CURRENT_USER, other)

    listed = run("--lang", "en", "--offline", os.path.join(ROOT, "samples", "list", "v1"), os.path.join(lab, "HelloTool-2.4.1-setup.exe"))
    check("the same program in a terminal", listed.returncode == 0 and b"This is the same file as Hello Tool 2.4.1" in listed.stdout, listed.stdout.decode("utf-8", "replace"))
finally:
    run("menu", "remove")
    shutil.rmtree(lab, ignore_errors=True)
print("%d wrong" % bad)
sys.exit(1 if bad else 0)
