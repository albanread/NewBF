// N43: what goes round without end. (Nothing else is said of such a program.)
using System;
using System.Collections;

class A : B { }                                    // refuse: `A` derives from itself: `A` from `B` from `A`
class B : A { }                                    // refuse: `B` derives from itself
class G<T> : H<T> { }                              // refuse: `G` derives from itself
class H<T> : G<T> { }                              // refuse: `H` derives from itself
interface IA : IB { }                              // refuse: `IA` derives from itself
interface IB : IA { }                              // refuse: `IB` derives from itself
struct S : S { }                                   // refuse: `S` derives from itself
class O : O.Inner { public class Inner { } }       // refuse: which is declared in `O` itself
typealias X = Y;                                   // refuse: `X` is an alias of itself
typealias Y = X;                                   // refuse: `Y` is an alias of itself

class Program { static void Main() { } }
