// expect: 42
// N46: SHA256 in a program that names no other hash, at once and in pieces.
using System;
using System.Security.Cryptography;

class Program {
	static int32 Main() {
		String text = "Beef";
		let whole = SHA256.Hash(.((uint8*)text.Ptr, text.Length));
		SHA256 parts = scope .();
		parts.Update(.((uint8*)text.Ptr, 2));
		parts.Update(.((uint8*)text.Ptr + 2, 2));
		String a = whole.ToString(.. scope .()), b = parts.Finish().ToString(.. scope .());
		Console.WriteLine(a);
		return a == b && a == "BEA05E634CB6FB72739335FEF27DE877AC6F416D632ABDE70E013A29C7F349EF" ? 42 : 1;
	}
}
