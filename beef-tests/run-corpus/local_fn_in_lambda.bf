// expect: 0
// N17: local functions declared inside lambda bodies (upstream
// LocalFunctions.bf TestC/F/H): a lambda inside a local function, a local
// function inside a lambda, a lambda calling its frame's local function,
// and a call before the declaration when the body names no later local
// (a block's `const` locals are hoisted).
using System;
class Program {
	static int TestC() {
		int a = 1;
		const int c = 10;
		Action OuterLocal() {
			return new [&] () => {
				void FuncA() { FuncB(); }
				void FuncB() { a += c; }
				FuncA();
			};
		}
		var act = OuterLocal();
		act();
		delete act;
		return a;
	}
	static int TestF() {
		int a = 1;
		const int c = 100;
		Action act = scope [&] () => {
			void FuncA() {
				FuncB();
				const int d = 1000;
				void FuncB() { a += c; a += d; }
			}
			FuncA();
		};
		act();
		return a;
	}
	static int TestH() {
		int a = 1;
		void FuncA(int b) {
			a += 100;
			if (b == 0) FuncB();
		}
		void FuncB() {
			Action act = scope [&] () => { FuncA(1); };
			act();
		}
		FuncA(0);
		return a;
	}
	public static int32 Main() {
		int32 bad = 0;
		if (TestC() != 11) { bad |= 1; }
		if (TestF() != 1101) { bad |= 2; }
		if (TestH() != 201) { bad |= 4; }
		return bad;
	}
}
