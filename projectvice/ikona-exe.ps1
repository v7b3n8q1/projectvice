# Puts an .ico into a program's resources (icon group 1): ikona-exe.ps1 -Exe <exe> -Ico <ico>
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Ico)
Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices;
public static class IconRes {
 [DllImport("kernel32", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr BeginUpdateResource(string f, bool del);
 [DllImport("kernel32", SetLastError=true)] static extern bool UpdateResource(IntPtr h, IntPtr type, IntPtr name, ushort lang, byte[] data, int size);
 [DllImport("kernel32", SetLastError=true)] static extern bool EndUpdateResource(IntPtr h, bool discard);
 public static void Set(string exe, string ico) {
  byte[] b = File.ReadAllBytes(ico); int n = BitConverter.ToUInt16(b, 4); var g = new MemoryStream(); var w = new BinaryWriter(g); w.Write((ushort)0); w.Write((ushort)1); w.Write((ushort)n);
  IntPtr h = BeginUpdateResource(exe, false); if (h == IntPtr.Zero) throw new System.ComponentModel.Win32Exception();
  for (int i = 0; i < n; i++) { int e = 6 + 16 * i, size = BitConverter.ToInt32(b, e + 8), at = BitConverter.ToInt32(b, e + 12); byte[] d = new byte[size]; Array.Copy(b, at, d, 0, size);
   if (!UpdateResource(h, (IntPtr)3, (IntPtr)(i + 1), 0, d, size)) throw new System.ComponentModel.Win32Exception(); w.Write(b, e, 12); w.Write((ushort)(i + 1)); }
  byte[] gd = g.ToArray(); if (!UpdateResource(h, (IntPtr)14, (IntPtr)1, 0, gd, gd.Length) || !EndUpdateResource(h, false)) throw new System.ComponentModel.Win32Exception();
 } }
'@
[IconRes]::Set((Resolve-Path $Exe).Path, (Resolve-Path $Ico).Path); "icon put into $(Split-Path $Exe -Leaf)"
