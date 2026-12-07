# Rules for the release build (R8). Everything below is needed because the Rust bridge is reached
# through JNA, which finds classes, fields and methods by name at run time.

# The UniFFI bindings (package uniffi.sid_mobile): JNA reads their Structure fields, Callback
# methods and Library interfaces by reflection, so none of them may be renamed or removed.
-keep class uniffi.** { *; }

# JNA itself, and everything that extends or implements a JNA type.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.** { public *; }

# JNA refers to AWT classes that Android does not have; they are never reached on Android.
-dontwarn java.awt.**

# Annotations (for example Structure.FieldOrder), generic signatures and inner classes are read by reflection.
-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod

# Native method names must stay as they are.
-keepclasseswithmembernames class * {
    native <methods>;
}

# The app has no WebView JavaScript interface (@JavascriptInterface), so there is nothing to keep for one.
