// N39: with the checks on, a cast to a class the object is not of stops the
// program and names the line. Each test's program is this file with one value
// for `which`; 0 to 3 are casts that hold.
using System;

class Animal { public int mLegs = 4; }
class Dog : Animal { public int mBones = 3; }
class Puppy : Dog { }
class Cat : Animal { public int mLives = 9; }
interface INamed { String Name(); }
class Named : Animal, INamed { public String Name() => "named"; }

class Program {
	static int Test(int which) {
		Animal cat = scope Cat();
		Object five = 5;
		switch (which) {
		case 0: Animal a = scope Puppy(); return ((Dog)a).mBones;
		case 1: Animal a = null; Dog d = (Dog)a; return d == null ? 3 : 0;
		case 2: Object o = scope String("abc"); return ((String)o).Length;
		case 3: Animal a = scope Named(); return ((INamed)a).Name().Length - 2;
		case 4: return ((Dog)cat).mBones;
		case 5: return ((String)five).Length;
		case 6: return ((INamed)cat).Name().Length;
		case 7: Object o = cat; return ((Puppy)o).mBones;
		default: return 0;
		}
	}

	static int32 Main() {
		return Test(0) == 3 ? 0 : 1;
	}
}
