package org.telcoray.digitaldetox;
import android.content.Context;
import android.security.keystore.*;
import android.util.Base64;
import java.security.KeyStore;
import javax.crypto.*;
import javax.crypto.spec.GCMParameterSpec;
final class Vault {
 static SecretKey key() throws Exception {
  KeyStore ks=KeyStore.getInstance("AndroidKeyStore");ks.load(null);
  if(!ks.containsAlias("detox-sync")) { KeyGenerator g=KeyGenerator.getInstance("AES","AndroidKeyStore");g.init(new KeyGenParameterSpec.Builder("detox-sync",KeyProperties.PURPOSE_ENCRYPT|KeyProperties.PURPOSE_DECRYPT).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build());g.generateKey(); }
  return (SecretKey)ks.getKey("detox-sync",null);
 }
 static void save(Context c,String group) throws Exception {put(c,"",group);}
 static String load(Context c) throws Exception {return get(c,"");}
 /** Other people's devices with their keys, see Links */
 static void saveLinks(Context c,String links) throws Exception {put(c,"links_",links);}
 static String loadLinks(Context c) throws Exception {return get(c,"links_");}
 private static void put(Context c,String name,String text) throws Exception { Cipher x=Cipher.getInstance("AES/GCM/NoPadding");x.init(Cipher.ENCRYPT_MODE,key());c.getSharedPreferences("vault",0).edit().putString(name+"iv",Base64.encodeToString(x.getIV(),0)).putString(name+"data",Base64.encodeToString(x.doFinal(text.getBytes(java.nio.charset.StandardCharsets.UTF_8)),0)).commit(); }
 private static String get(Context c,String name) throws Exception { var p=c.getSharedPreferences("vault",0);String s=p.getString(name+"data",null);if(s==null)return null;Cipher x=Cipher.getInstance("AES/GCM/NoPadding");x.init(Cipher.DECRYPT_MODE,key(),new GCMParameterSpec(128,Base64.decode(p.getString(name+"iv",""),0)));return new String(x.doFinal(Base64.decode(s,0)),java.nio.charset.StandardCharsets.UTF_8); }
 static void clearGroup(Context c){c.getSharedPreferences("vault",0).edit().remove("iv").remove("data").commit();}
 static void clear(Context c){c.getSharedPreferences("vault",0).edit().clear().commit();}
}
