// N43: types that hold themselves, and constants made of themselves.
using System;
using System.Collections;

struct S { S mS; }                                 // refuse: a `S` cannot have a `S` in it
struct T { U[2] mU; }                              // refuse: a `T` cannot have a `T` in it (by way of `U`)
struct U { T? mT; }                                // refuse: a `U` cannot have a `U` in it (by way of `T`)
struct V { (V, int) mV; }                          // refuse: a `V` cannot have a `V` in it
enum E { case A(E e); case B; }                    // refuse: a `E` cannot have a `E` in it
class G<P> { G<G<P>> mG; }                         // refuse: `G` has no end
struct L { L* mNext; List<L> mAll; M mM; }
class M { L mL; M mM; Node<int> mN; }
class Node<P> { Node<P> mNext; P mP; }

class Program
{
	const int cA = cB + 1;                          // refuse: the constant `cA` is made of itself
	const int cB = cA;                              // refuse: the constant `cB` is made of itself
	const int cC = 3;
	const int cD = cC;
	static void Main() { }
}
