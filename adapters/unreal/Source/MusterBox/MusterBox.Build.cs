// MusterBox.Build.cs — Runtime module
using UnrealBuildTool;
using System.IO;

public class MusterBox : ModuleRules
{
	public MusterBox(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;

		PublicDependencyModuleNames.AddRange(new string[]
		{
			"Core",
			"CoreUObject",
			"Engine"
		});

		PrivateDependencyModuleNames.AddRange(new string[]
		{
			"Projects",        // IPluginManager for ThirdParty lib path discovery
			"Json",            // auth JSON marshaling (type conversion only)
			"JsonUtilities"    // status JSON projection
		});

		// Third-party: the frozen MusterBox C ABI (include + per-platform libs).
		LoadMusterBoxSDK(Target);
	}

	private void LoadMusterBoxSDK(ReadOnlyTargetRules Target)
	{
		var RootDir = Path.GetFullPath(Path.Combine(ModuleDirectory, "..", ".."));
		var ThirdParty = Path.Combine(RootDir, "ThirdParty", "MusterBoxSDK");
		var IncludeDir = Path.Combine(ThirdParty, "include");
		var LibDir = Path.Combine(ThirdParty, "lib");

		if (!Directory.Exists(IncludeDir))
		{
			throw new BuildException("MusterBox SDK ThirdParty include directory missing: " + IncludeDir);
		}
		PublicIncludePaths.Add(IncludeDir);

		// Layout mirrors docs/unreal/INSTALL.md and the Unity NativePluginImporter
		// mapping. The packaged plugin ships these artifacts (package-unreal.sh).
		// A missing library for the current platform is a hard build error with
		// an actionable message — the adapter cannot link without the runtime.
		string PlatformDir = null;
		string LibFile = null;
		string DelayLoadDll = null;
		bool bStaticArchive = false;

		if (Target.Platform == UnrealTargetPlatform.Win64)
		{
			// Windows ships musterbox_ffi.dll + an import library. The import
			// library is generated at package time (llvm-dlltool) and is required
			// for the delay-load link below.
			PlatformDir = Path.Combine(LibDir, "Windows");
			LibFile = Path.Combine(PlatformDir, "musterbox_ffi.lib");
			DelayLoadDll = "musterbox_ffi.dll";
		}
		else if (Target.Platform == UnrealTargetPlatform.Mac)
		{
			var Arch = (Target.Architecture == UnrealArch.Arm64) ? "arm64" : "x86_64";
			PlatformDir = Path.Combine(LibDir, "Mac", Arch);
			LibFile = Path.Combine(PlatformDir, "libmusterbox_ffi.dylib");
		}
		else if (Target.Platform == UnrealTargetPlatform.Linux)
		{
			PlatformDir = Path.Combine(LibDir, "Linux");
			LibFile = Path.Combine(PlatformDir, "libmusterbox_ffi.so");
		}
		else if (Target.Platform == UnrealTargetPlatform.Android)
		{
			PlatformDir = Path.Combine(LibDir, "Android", "arm64-v8a");
			LibFile = Path.Combine(PlatformDir, "libmusterbox_ffi.so");
		}
		else if (Target.Platform == UnrealTargetPlatform.IOS)
		{
			PlatformDir = Path.Combine(LibDir, "IOS");
			LibFile = Path.Combine(PlatformDir, "libmusterbox_ffi.a");
			bStaticArchive = true;
		}

		if (PlatformDir == null)
		{
			// Unsupported platform: compile headers-only so tooling still works;
			// IsSdkRuntimeAvailable() gates the runtime at load time.
			PublicDefinitions.Add("MBX_UNSUPPORTED_PLATFORM=1");
			return;
		}

		if (LibFile == null || !File.Exists(LibFile))
		{
			throw new BuildException(
				"MusterBox SDK runtime not found for " + Target.Platform + ": " + LibFile +
				". Install the matching native library under ThirdParty/MusterBoxSDK/lib/ " +
				"per docs/unreal/INSTALL.md (packaged by scripts/package-unreal.sh).");
		}

		PublicLibraryPaths.Add(PlatformDir);
		PublicAdditionalLibraries.Add(LibFile);

		if (DelayLoadDll != null)
		{
			// Windows: link the import library now, load the DLL at first call.
			PublicDelayLoadDLLs.Add(DelayLoadDll);
			RuntimeDependencies.Add(Path.Combine(PlatformDir, DelayLoadDll),
				StagedFileType.NonUFS);
		}
		else if (!bStaticArchive)
		{
			// Shared libraries must be copied next to the game binary at
			// packaging time; static archives are already inside the link.
			var SharedFile = Path.Combine(PlatformDir, Path.GetFileName(LibFile));
			RuntimeDependencies.Add(SharedFile, StagedFileType.NonUFS);
		}
	}
}
