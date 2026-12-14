// N44: what an interface cannot have (in a generic one it was taken, and what
// was read of it was anything).
using System;

interface IOne {
	const int cMost = 4; // refuse: an interface has no fields: make it a property
	int F();
}
interface ITwo<T> {
	int mCount; // refuse: an interface has no fields: make it a property
	this(int a); // refuse: an interface has no constructors
	T G();
}
class Program { static void Main() { } }
