// NewBF corlib — the standard named delegate types (N6, generic delegates).
//
// `Predicate<T>` and `Action` are upstream Beef corlib's own declarations
// (BeefLibs/corlib/src/Predicate.bf, Delegate.bf):
//   Copyright (c) 2019 BeefyTech LLC — MIT License (see beef-tests/UPSTREAM-LICENSE.txt).
// `Action<T…>` / `Func<…, TResult>` follow the same shape (`TResult` last),
// the names newcomers reach for. Every delegate is the one 16-byte `$Func`
// value; a generic delegate's instantiation is just its substituted signature
// (sema `gen_delegate_sigs`).
namespace System
{
	delegate void Action();
	// N15: upstream's EventHandler.bf / EventArgs.bf (same copyright).
	delegate void EventHandler(Object sender, EventArgs e);
	class EventArgs
	{
		static EventArgs sEmpty;
		/// N35: the arguments of an event that has none (made on first use,
		/// so that a program that raises no event pays nothing).
		public static EventArgs Empty
		{
			get
			{
				if (sEmpty == null) { sEmpty = new EventArgs(); }
				return sEmpty;
			}
		}
	}
	delegate void Action<T>(T arg);
	delegate void Action<T1, T2>(T1 arg1, T2 arg2);
	delegate void Action<T1, T2, T3>(T1 arg1, T2 arg2, T3 arg3);

	delegate TResult Func<TResult>();
	delegate TResult Func<T, TResult>(T arg);
	delegate TResult Func<T1, T2, TResult>(T1 arg1, T2 arg2);
	delegate TResult Func<T1, T2, T3, TResult>(T1 arg1, T2 arg2, T3 arg3);

	delegate bool Predicate<T>(T val);
}
