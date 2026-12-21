package org.telcoray.digitaldetox;
import static org.junit.Assert.*;
import java.util.*;
import org.json.*;
import org.junit.Test;
public class LinksTest {
 private static JSONObject key(String id)throws JSONException{return new JSONObject().put("id",id).put("key",new JSONArray());}
 @Test public void addsReplacesAndRemoves()throws Exception{
  JSONArray links=Links.with(new JSONArray(),"1","Phone","friend",key("a"),Set.of());
  // Another friend with the same phone, both on: both kept
  links=Links.with(links,"2","Phone","friend",key("b"),Set.of("1"));
  assertEquals(2,links.length());
  // Paired again with another role: one entry, with the new key
  links=Links.with(links,"2","Phone","partner",key("c"),Set.of("1"));
  assertEquals(2,links.length());
  assertEquals("c",links.getJSONObject(1).getJSONObject("group").getString("id"));
  // Reinstalled: new id, the old one silent
  links=Links.with(links,"3","Phone","friend",key("d"),Set.of());
  assertEquals(2,links.length());
  assertEquals(1,Links.without(links,"3").length());
 }
 @Test public void noticesAKeySharedBy2150()throws Exception{
  JSONArray links=Links.with(new JSONArray(),"1","Phone","friend",key("a"),Set.of());
  assertFalse(Links.sharedGroup(Map.of("1","friend","2","own"),links));
  assertTrue(Links.sharedGroup(Map.of("1","friend","3","child"),links));
  assertFalse(Links.sharedGroup(Map.of(),new JSONArray()));
 }
 @Test public void ownDevicesComeFirstAndFriendsLast(){
  List<String> roles=new ArrayList<>(List.of("friend","child","partner","own","parent"));
  roles.sort(Comparator.comparingInt(Links::order));
  assertEquals(List.of("own","partner","child","parent","friend"),roles);
 }
 @Test public void nicknamesAreTrimmedAndCut(){
  assertEquals("Anna",Links.nickname("  Anna "));
  assertEquals("",Links.nickname("   "));
  assertEquals(Links.MAX_NICKNAME,Links.nickname("a".repeat(100)).length());
 }
 @Test public void statusFollowsTheRealLock()throws Exception{
  JSONObject detox=new JSONObject().put("kind","detox").put("ends_at",50);
  assertEquals("detox",Links.status(detox,true,50).getString("kind"));
  // Left with the emergency exit
  assertEquals("idle",Links.status(detox,false,0).getString("kind"));
  assertEquals("pomodoro",Links.status(new JSONObject().put("kind","pomodoro"),true,50).getString("kind"));
 }
}
