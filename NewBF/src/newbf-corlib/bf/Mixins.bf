// NewBF corlib — upstream's global container mixins (System.bf's `static`
// block: ClearAndDeleteItems!, DeleteContainerAndItems!, ...).
// Ported from Beef's corlib, Copyright (c) 2019 BeefyTech LLC (MIT).
namespace System
{
	static
	{
		public static mixin DeleteContainerAndItems(var container)
		{
			if (container != null)
			{
				for (var value in container)
					delete value;
				delete container;
			}
		}

		public static mixin ClearAndDeleteItems(var container)
		{
			for (var value in container)
				delete value;
			container.Clear();
		}

		public static mixin DeleteAndClearItems(var container)
		{
			for (var value in container)
				delete value;
			container.Clear();
		}

		public static mixin DeleteDictionaryAndKeys(var container)
		{
			if (container != null)
			{
				for (var value in container)
					delete value.key;
				delete container;
			}
		}

		public static mixin DeleteDictionaryAndValues(var container)
		{
			if (container != null)
			{
				for (var value in container)
					delete value.value;
				delete container;
			}
		}

		public static mixin DeleteDictionaryAndKeysAndValues(var container)
		{
			if (container != null)
			{
				for (var value in container)
				{
					delete value.key;
					delete value.value;
				}
				delete container;
			}
		}

		public static void ThrowUnimplemented()
		{
			Runtime.FatalError("Not implemented");
		}

		public static mixin NOP()
		{
		}

		// The value of a result; an error leaves the method with it.
		public static mixin Try(var result)
		{
			if (result case .Err(var err))
				return .Err((.)err);
			result.Get()
		}

		public static mixin TrySilent(var result)
		{
			if (result case .Err)
				return default;
			result.Get()
		}

		public static mixin Swap(var a, var b)
		{
			let temp = a;
			a = b;
			b = temp;
		}

		public static mixin DeleteAndNullify(var val)
		{
			delete val;
			val = null;
		}
	}
}
