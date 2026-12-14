// N43: literals, types and pointers, used wrongly.
using System;
using System.Collections;
using System.IO;

class D { public int mN; }
class Program {
static void Two(int a, int b) {}

	static int T0()
	{
		int a = 3; D d = scope .(); List<int> l = scope .();
		{ defer d.Dispose(); }                                       // refuse: `D` has no method `Dispose`
		{ defer d.Nope(3); }                                         // refuse: `D` has no method `Nope`
		{ defer Two(1); }                                            // refuse: `Two` takes 2 arguments, not 1
		{ for (int i in 0..<3) defer:: d.Nope(i); }                  // refuse: `D` has no method `Nope`
		{ Two(1, 2, 3); }                                            // refuse: `Two` takes 2 arguments, not 3
		{ let q = "a" == 3; }                                        // refuse: no `==` takes `String` and `int`
		{ let q = 'ab'; }                                            // refuse: too many characters in a character literal
		{ let q = "\q"; }                                            // refuse: `\q` stands for no character: write `\\` for a backslash
		{ let q = a ? 1 : 2; }                                       // refuse: cannot convert `int` to `bool`
		{ let q = (a) 3; }                                           // refuse: the type `a` does not exist
		{ let q = (Nope)3; }                                         // refuse: the type `Nope` does not exist
		{ let q = (d)3; }                                            // refuse: the type `d` does not exist
		{ let q = d is Nope; }                                       // refuse: the type `Nope` does not exist
		{ let q = d as Nope; }                                       // refuse: the type `Nope` does not exist
		{ let q = typeof(Nope); }                                    // refuse: the type `Nope` does not exist
		{ let q = typeof(d); }                                       // refuse: the type `d` does not exist
		{ let q = sizeof(d); }                                       // refuse: the type `d` does not exist
		{ let q = default(Nope); }                                   // refuse: the type `Nope` does not exist
		{ let q = new Nope(); }                                      // refuse: the type `Nope` does not exist
		{ let q = new int["a"]; }                                    // refuse: cannot convert `String` to `int`
		{ let q = new int[](1, "a"); }                               // refuse: cannot convert `String` to `int`
		{ let q = new D() { mN = "a" }; }                            // refuse: cannot convert `String` to `int`
		{ delete l[0]; }                                             // refuse: cannot delete a `int`: it is a value, and nothing made with `new`
		{ a.mN = 3; }                                                // refuse: `int` has no member `mN`
		{ &a = 3; }                                                  // refuse: cannot convert `int` to `int*`
		return 0;
	}

	static int T1()
	{
		int a = 3; D d = scope .(); List<int> l = scope .();
		{ let q = &d.mN; *q = "a"; }                                 // refuse: cannot convert `String` to `int`
		{ int* q = &a; q += "a"; }                                   // refuse: `+=` does not take a `String`: a `int*` is moved by a whole number
		{ int* q = &a; q = a; }                                      // refuse: cannot convert `int` to `int*`
		{ int* q = a; }                                              // refuse: cannot convert `int` to `int*`
		{ void* q = &a; *q = 3; }                                    // refuse: cannot assign to `*q`: it gives nothing
		{ void* q = d; }                                             // refuse: cannot convert `D` to `void*`
		{ var q = null; }                                            // refuse: `null` does not tell what `q` is: write its type
		{ String q = null; q ?? 3; }                                 // refuse: the two sides of `??` are `String` and `int`, and neither converts to the other
		{ let q = d?.mN; int r = q; }                                // refuse: cannot convert `int?` to `int`
		{ let q = d?.mNope; }                                        // refuse: `D` has no member `mNope`
		{ let q = a?.mN; }                                           // refuse: `int` has no member `mN`
		{ let q = "\xFF"; }                                          // refuse: `\xFF` is no character alone: a text is of UTF-8, so write `\u{FF}`
		{ let q = '\q'; }                                            // refuse: `\q` stands for no character: write `\\` for a backslash
		{ let q = "\x4"; }                                           // refuse: `\x` wants two hexadecimal digits after it
		{ int* p = &a; p += 1.5; }                                   // refuse: `+=` does not take a `double`: a `int*` is moved by a whole number
		{ int* p = &a; int* r = &a; p -= r; }                        // refuse: `-=` does not take a `int*`: a `int*` is moved by a whole number
		{ a <<= 70; }                                                // refuse: a `int` is not shifted by 70: it has 64 bits
		{ a += null; }                                               // refuse: cannot convert `null` to `int`
		{ yield return 3; }                                          // refuse: `yield` gives the elements of a `List<T>`, and this method returns a `int`
		return 0;
	}

	public static void Main() { }
}
