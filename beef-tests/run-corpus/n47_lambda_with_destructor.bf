// expect: 15
// N47: a lambda with a '~', and HashSet.Add(item, out place).
using System;
class Pe { public int k; public this(int k) { this.k = k; } public int GetHashCode() => k; public static bool operator==(Pe a, Pe b) => (Object)a == b || a.k == b.k; }
class Program { static int sN;
 static void Run(delegate void() d) { d(); delete d; }
 public static int32 Main() { let set = scope System.Collections.HashSet<String>(); String s = new String("x"); String* at;
  if (set.Add(s, out at)) *at = s;
  Run(new () => { sN += 1; } ~ { sN += 10; });
  String t = new String("abc"); Run(new () => { sN += t.Length; } ~ { delete t; });
  DeleteContainerAndItems!(new System.Collections.List<String>());
  for (let z in set) delete z;
  return (int32)(sN + set.Count); } } // 15
