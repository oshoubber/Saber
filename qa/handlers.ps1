$ErrorActionPreference="Stop"
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class SnipmaHandlers {
  [ComImport, Guid("F04061AC-1659-4a3f-A954-775AA57FC083"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  public interface Handler {
    void GetName([MarshalAs(UnmanagedType.LPWStr)]out string name);
    void GetUIName([MarshalAs(UnmanagedType.LPWStr)]out string name);
  }
  [ComImport, Guid("973810ae-9599-4b88-9e4d-6ee98c9552da"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  public interface Items {
    [PreserveSig] int Next(uint n, [MarshalAs(UnmanagedType.Interface)]out Handler handler,out uint count);
  }
  [DllImport("shell32.dll", CharSet=CharSet.Unicode, ExactSpelling=true)]
  public static extern int SHAssocEnumHandlers(string ext,uint filter,out Items items);
  public static string Find(string ext) {
    Items items;
    Marshal.ThrowExceptionForHR(SHAssocEnumHandlers(ext,0,out items));
    Handler entry;
    uint n;
    while(items.Next(1,out entry,out n)==0 && n>0) {
      try {
       string name,label;
       entry.GetName(out name);entry.GetUIName(out label);
       if((name+" "+label).IndexOf("Snipma",StringComparison.OrdinalIgnoreCase)>=0) return ext+" "+label+" "+name;
      } catch (COMException) {}
    }
    return ext+" missing";
  }
}
'@
foreach($ext in '.mp4','.mov','.webm','.mkv'){[SnipmaHandlers]::Find($ext)}
