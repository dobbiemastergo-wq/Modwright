# Fills in the Windows file picker that Packyard has open, and presses its main
# button. Playwright can't: the picker belongs to Windows and not to the page.
param([Parameter(Mandatory)][string]$Path, [string]$App = "packyard")
$ErrorActionPreference = "Stop"

Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class Picker {
    delegate bool Visit(IntPtr window, IntPtr extra);
    [DllImport("user32.dll")] static extern bool EnumWindows(Visit visit, IntPtr extra);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, Visit visit, IntPtr extra);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] static extern IntPtr GetParent(IntPtr window);
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr dialog, int id);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int size);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);

    const uint EM_SETSEL = 0x00B1, WM_CHAR = 0x0102, BM_CLICK = 0x00F5;
    const int IDOK = 1, FOLDER_NAME = 1152;

    static string ClassOf(IntPtr window) {
        var name = new StringBuilder(64);
        GetClassName(window, name, name.Capacity);
        return name.ToString();
    }

    /// The open picker of this process, or zero.
    public static IntPtr Find(uint process) {
        var found = IntPtr.Zero;
        EnumWindows((window, _) => {
            uint owner;
            GetWindowThreadProcessId(window, out owner);
            if (owner == process && IsWindowVisible(window) && ClassOf(window) == "#32770" && NameBox(window) != IntPtr.Zero)
                found = window;
            return found == IntPtr.Zero;
        }, IntPtr.Zero);
        return found;
    }

    /// The picker for a folder has it right in the dialog.
    static IntPtr NameBox(IntPtr picker) {
        var found = GetDlgItem(picker, FOLDER_NAME);
        if (found != IntPtr.Zero && ClassOf(found) == "Edit" && IsWindowVisible(found)) return found;
        found = IntPtr.Zero;
        EnumChildWindows(picker, (window, _) => {
            if (ClassOf(window) == "Edit" && IsWindowVisible(window) && ClassOf(GetParent(window)) == "ComboBox")
                found = window;
            return found == IntPtr.Zero;
        }, IntPtr.Zero);
        return found;
    }

    public static void Choose(IntPtr picker, string path) {
        // Typed over the suggestion letter by letter: the picker for saving
        // ignores a name that is put in its box in one go.
        var box = NameBox(picker);
        SendMessage(box, EM_SETSEL, IntPtr.Zero, new IntPtr(-1));
        foreach (var letter in path) SendMessage(box, WM_CHAR, new IntPtr(letter), IntPtr.Zero);
        PostMessage(GetDlgItem(picker, IDOK), BM_CLICK, IntPtr.Zero, IntPtr.Zero);
    }
}
"@

$process = (Get-Process $App).Id
$picker = [IntPtr]::Zero
for ($i = 0; $i -lt 300 -and $picker -eq [IntPtr]::Zero; $i++) {
    Start-Sleep -Milliseconds 100
    $picker = [Picker]::Find($process)
}
if ($picker -eq [IntPtr]::Zero) { throw "The file picker didn't open" }
Start-Sleep -Seconds 1 # It fills in its own suggestion just after it opens.
[Picker]::Choose($picker, $Path)
for ($i = 0; $i -lt 100; $i++) {
    Start-Sleep -Milliseconds 100
    if ([Picker]::Find($process) -eq [IntPtr]::Zero) { exit 0 }
}
throw "The file picker didn't accept $Path"
