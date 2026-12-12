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

		public static mixin DeleteAndNullify(var val)
		{
			delete val;
			val = null;
		}
	}
}
