package org.telcoray.digitaldetox;
import java.util.*;
import org.json.*;
/** Other people's devices (partner, child, parent, friend). Each has a key of its own, never the
 * one your own devices share: [{"peer","name","role","group":{"id","key"}}], kept in the Vault. */
final class Links {
 /** The list with this device added, instead of its old entry. One with the same name and role that isn't online is the same device reinstalled. */
 static JSONArray with(JSONArray links,String peer,String name,String role,JSONObject group,Set<String> online)throws JSONException{
  JSONArray kept=new JSONArray();
  for(int i=0;i<links.length();i++){JSONObject l=links.getJSONObject(i);
   boolean reinstalled=l.optString("name").equals(name)&&l.optString("role").equals(role)&&!online.contains(l.optString("peer"));
   if(!l.optString("peer").equals(peer)&&!reinstalled)kept.put(l);}
  return kept.put(new JSONObject().put("peer",peer).put("name",name).put("role",role).put("group",group));
 }
 static JSONArray without(JSONArray links,String peer)throws JSONException{
  JSONArray kept=new JSONArray();for(int i=0;i<links.length();i++)if(!links.getJSONObject(i).optString("peer").equals(peer))kept.put(links.getJSONObject(i));return kept;
 }
 /** 2.15.0 gave other people's devices the key of your own ones: true if a role has no key of its own */
 static boolean sharedGroup(Map<String,String> roles,JSONArray links){
  for(var e:roles.entrySet())if(!"own".equals(e.getValue())){boolean linked=false;
   for(int i=0;i<links.length();i++)linked|=links.optJSONObject(i)!=null&&links.optJSONObject(i).optString("peer").equals(e.getKey());
   if(!linked)return true;}
  return false;
 }
 /** For the list: your own devices, then partners, parents and children, friends */
 static int order(String role){return switch(role){case "own"->0;case "partner"->1;case "parent","child"->2;case "friend"->3;default->4;};}
 static final int MAX_NICKNAME=30;
 /** Without spaces around it and not too long; "" means the device's own name */
 static String nickname(String text){String t=text.trim();return t.codePointCount(0,t.length())<=MAX_NICKNAME?t:t.substring(0,t.offsetByCodePoints(0,MAX_NICKNAME));}
 /** What this phone is doing, for the people whose role lets them see it */
 static JSONObject status(JSONObject shared,boolean locked,long lockEnds)throws JSONException{
  if(shared.optString("kind").equals("pomodoro"))return shared;
  return locked?new JSONObject().put("kind","detox").put("ends_at",lockEnds):new JSONObject().put("kind","idle");
 }
}
