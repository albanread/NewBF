// expect: 1
// N35: generic methods told apart by their number of arguments, a delegate
// whose parameter is a delegate, and an inferred call inside a lambda.
using System;
using System.Collections;
class CT { public int Test; }
class Program {
	public static void ForEach<TList, TValue, TDlg>(this TList list, TDlg dlg)
			where TList : concrete, IEnumerable<TValue>
			where TDlg : delegate void(TValue)
		{
			for (let item in list)
				dlg(item);
		}
	static List<CT> sList = new .() ~ delete _;
	public static void Test<F>(F func)
			where F: delegate void(delegate void(String, int))
	{
			int n = 0;
			delegate void(String, int) setError = scope (errStr, args) => {  };
			delegate void() call = scope () => func(setError);
			call();
	}
	public static void Test<T>() where T : var
	{
		Test((e) => e("hi!", 3));
	}
	public static int32 Main() {
		sList.Add(scope .());
		int i = 0;
		sList.ForEach((l) => sList.ForEach((l) =>
			{
				i++;
			}));
		Test<int>();
		return (.)i;
	}
}
