# Fills in the Windows file picker that Modwright has open, and presses its main
# button. Playwright can't: the picker belongs to Windows and not to the page.
param([Parameter(Mandatory)][string]$Path)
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
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr w, string l);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);

    const uint WM_SETTEXT = 0x000C, BM_CLICK = 0x00F5;
    const int IDOK = 1;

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

    static IntPtr NameBox(IntPtr picker) {
        var found = IntPtr.Zero;
        EnumChildWindows(picker, (window, _) => {
            if (ClassOf(window) == "Edit" && IsWindowVisible(window) && ClassOf(GetParent(window)) == "ComboBox")
                found = window;
            return found == IntPtr.Zero;
        }, IntPtr.Zero);
        return found;
    }

    public static void Choose(IntPtr picker, string path) {
        SendMessage(NameBox(picker), WM_SETTEXT, IntPtr.Zero, path);
        PostMessage(GetDlgItem(picker, IDOK), BM_CLICK, IntPtr.Zero, IntPtr.Zero);
    }
}
"@

$app = (Get-Process modwright).Id
$picker = [IntPtr]::Zero
for ($i = 0; $i -lt 60 -and $picker -eq [IntPtr]::Zero; $i++) {
    Start-Sleep -Milliseconds 500
    $picker = [Picker]::Find($app)
}
if ($picker -eq [IntPtr]::Zero) { throw "The file picker didn't open" }
Start-Sleep -Seconds 1 # It fills in its own suggestion just after it opens.
[Picker]::Choose($picker, $Path)
for ($i = 0; $i -lt 20; $i++) {
    Start-Sleep -Milliseconds 500
    if ([Picker]::Find($app) -eq [IntPtr]::Zero) { exit 0 }
}
throw "The file picker didn't accept $Path"
