package org.telcoray.digitaldetox;
import android.app.*;
import android.content.*;
import android.os.*;
import android.net.ConnectivityManager;
import android.net.LinkProperties;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.net.NetworkRequest;
import android.net.wifi.WifiManager;
import org.json.*;
import java.math.BigInteger;
import java.net.*;
import java.security.SecureRandom;
import java.util.*;

public final class DetoxService extends Service {
 static DetoxService instance;
 final Handler handler=new Handler(Looper.getMainLooper());
 JSONObject shared=new JSONObject(), pending;
 long version; String author="0",device,status="",code="",escaped="";
 boolean syncEnabled, nativeReady; long lockUntil,wallEnd; String lockKey="";
 // True for the Pomodoro started by itself each day: it stays on this phone, paired devices aren't told
 boolean local;
 // The recent emergency exits used here and on paired devices, [{"at":ms,"device":"..."}]: only
 // Session.EXITS_PER_DAY a day among all of them
 JSONArray exits=new JSONArray();
 // While the daily Pomodoro's notification counts down (elapsedRealtime), else 0
 long offerUntil;
 static final String START_DAILY="start_daily", NOT_TODAY="not_today", START_SET_TIME="start_set_time", SKIP_SET_TIME="skip_set_time", TAKE_BREAK="take_break", LATER_BREAK="later_break", ACCEPT_SUGGESTION="accept_suggestion", DISMISS_SUGGESTION="dismiss_suggestion";
 // Pending detox suggestion from a Partner/Friend (notification ID 5)
 int pendingSuggestionMinutes;
 // The set time (Schedule tab) whose warning is showing, else null
 Schedule.Due setTime;
 // "Break after 45 minutes" (Schedule tab), see BreakReminder
 final BreakReminder.Tracker breakTracker=new BreakReminder.Tracker();
 boolean breakOffered;
 // The focus time stops while none of your devices is used, see AwayPause. When this phone stopped
 // being used (Session.now()), else 0, and whether another device was in use since then
 long awaySince;boolean othersFollow;
 // What your own devices last said about being in use, and when one last was (Session.now())
 final Map<String,Boolean> inUse=new HashMap<>();long othersUsedAt;Boolean sentInUse;
 // Just unlocked: until then (elapsedRealtime) waits to hear what happened meanwhile, else 0
 long catchUpUntil,catchUpFrom;
 // Nobody answered: the time was worked out here, and a computer's own version of it counts more
 boolean guessed;
 // The paused Pomodoro that comes back after the break offered by BreakReminder, else null (see SetAside)
 JSONObject setAside;
 final long createdAt=SystemClock.elapsedRealtime();
 // Runs the tick at once: the phone may fall asleep right after its screen goes off
 final BroadcastReceiver screen=new BroadcastReceiver(){@Override public void onReceive(Context c,Intent i){handler.removeCallbacks(tick);tick.run();}};
 // Drops a remote Pomodoro after 60 s off Wi-Fi (e.g. leaving home onto mobile data)
 final WifiDropPolicy wifiDrop=new WifiDropPolicy();
 final Set<Network> wifiNetworks=new HashSet<>();
 final Map<String,String> peers=new LinkedHashMap<>();final Map<String,String> forms=new HashMap<>();final Map<String,Long> seen=new HashMap<>();
 final Map<String,String> roles=new HashMap<>();final Map<String,JSONObject> peerShared=new HashMap<>();
 // Other people's devices with their keys, see Links; `roles` has the same devices
 JSONArray links=new JSONArray();
 String sentStatus="";
 // Names given on this phone to other devices, by id: never sent, kept when a device is paired again
 JSONObject nicknames=new JSONObject();
 WifiManager.MulticastLock multicast;
 ConnectivityManager.NetworkCallback networkCallback;
 static JSONObject obj(Object... values){JSONObject o=new JSONObject();try{for(int i=0;i<values.length;i+=2)o.put((String)values[i],values[i+1]);}catch(JSONException e){throw new IllegalArgumentException(e);}return o;}
 JSONObject rpc(JSONObject o){try{JSONObject r=new JSONObject(NativeSync.call(o.toString()));if(r.has("error"))status=r.optString("error");return r;}catch(Exception|LinkageError e){status=getString(R.string.sync_unavailable,e.getMessage());return obj("error",status);}}
 @Override public void onCreate(){super.onCreate();instance=this;
  NotificationManager nm=getSystemService(NotificationManager.class);
  NotificationChannel sessionCh=new NotificationChannel("session",getString(R.string.channel_session),NotificationManager.IMPORTANCE_LOW);
  sessionCh.setSound(null,null);sessionCh.enableVibration(false);
  nm.createNotificationChannel(sessionCh);
  NotificationChannel dailyCh=new NotificationChannel("daily",getString(R.string.channel_daily),NotificationManager.IMPORTANCE_HIGH);
  dailyCh.enableVibration(true);dailyCh.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);
  nm.createNotificationChannel(dailyCh);
  startForeground(1,notification(getString(R.string.notif_ready_start)));
  var p=getSharedPreferences("session",0);device=p.getString("device",null);if(device==null){device=new BigInteger(64,new SecureRandom()).toString();p.edit().putString("device",device).commit();}
  syncEnabled=p.getBoolean("sync",false);version=p.getLong("version",0);author=p.getString("author","0");escaped=p.getString("escaped","");local=p.getBoolean("local",false);guessed=p.getBoolean("guessed",false);
  try{shared=new JSONObject(p.getString("shared","{\"kind\":\"idle\"}"));}catch(Exception e){shared=obj("kind","idle");}
  try{String kept=p.getString("set_aside",null);setAside=kept==null?null:new JSONObject(kept);}catch(Exception e){setAside=null;}
  try{exits=new JSONArray(p.getString("exits","[]"));}catch(Exception e){exits=new JSONArray();}
  try{JSONObject rm=new JSONObject(p.getString("roles","{}"));Iterator<String> it=rm.keys();while(it.hasNext()){String k=it.next();roles.put(k,rm.optString(k,"own"));}}catch(Exception ignored){}
  try{if(p.contains("pending"))pending=new JSONObject(p.getString("pending","{}"));}catch(Exception ignored){}
  String savedKey=p.getString("lockKey","");long savedEnd=p.getLong("wallEnd",0);if(savedEnd>Session.now()){lockKey=savedKey;wallEnd=savedEnd;lockUntil=SystemClock.elapsedRealtime()+Math.min(999*60000L,savedEnd-Session.now());}
  try{nicknames=new JSONObject(p.getString("nicknames","{}"));}catch(Exception ignored){}
  initSync();watchNetwork();handler.post(tick);
  IntentFilter used=new IntentFilter(Intent.ACTION_SCREEN_OFF);used.addAction(Intent.ACTION_USER_PRESENT);registerReceiver(screen,used);
 }
 JSONArray broadcastAddresses(){
  JSONArray a=new JSONArray();a.put("255.255.255.255");
  try{for(NetworkInterface n:Collections.list(NetworkInterface.getNetworkInterfaces()))if(n.isUp()&&!n.isLoopback())for(InterfaceAddress i:n.getInterfaceAddresses())if(i.getBroadcast()!=null)a.put(i.getBroadcast().getHostAddress());}catch(Exception ignored){}
  return a;
 }
 void refreshAddresses(){if(nativeReady)rpc(obj("op","addresses","addresses",broadcastAddresses()));}
 void watchNetwork(){
  ConnectivityManager cm=getSystemService(ConnectivityManager.class);if(cm==null)return;
  networkCallback=new ConnectivityManager.NetworkCallback(){
   @Override public void onAvailable(Network n){handler.post(()->{wifiNetworks.add(n);refreshAddresses();});}
   @Override public void onLinkPropertiesChanged(Network n,LinkProperties lp){handler.post(()->{wifiNetworks.add(n);refreshAddresses();});}
   @Override public void onLost(Network n){handler.post(()->{wifiNetworks.remove(n);refreshAddresses();});}
  };
  try{cm.registerNetworkCallback(new NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_WIFI).build(),networkCallback);}catch(Exception ignored){networkCallback=null;}
 }
 boolean wifiConnected(){
  if(networkCallback!=null)return !wifiNetworks.isEmpty();
  ConnectivityManager cm=getSystemService(ConnectivityManager.class);
  if(cm==null)return false;
  Network active=cm.getActiveNetwork();
  NetworkCapabilities caps=active==null?null:cm.getNetworkCapabilities(active);
  return caps!=null&&caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI);
 }
 boolean wifiEnabled(){
  WifiManager w=(WifiManager)getApplicationContext().getSystemService(WIFI_SERVICE);
  return w!=null&&w.isWifiEnabled();
 }
 void checkWifiDrop(){
  boolean remotePomodoro=!local&&running()&&!device.equals(author);
  if(wifiDrop.shouldDrop(SystemClock.elapsedRealtime(),wifiEnabled(),wifiConnected(),remotePomodoro,locked())){
   shared=obj("kind","idle");pending=null;version=0;author="0";local=false;escaped="";
   save();send(shared);
  }
 }
 /** Reads other people's devices. After 2.15.0, which gave them your own devices' key, leaves the group: everything is paired again. */
 void loadLinks()throws Exception{
  String saved=Vault.loadLinks(this);links=saved==null?new JSONArray():new JSONArray(saved);
  if(Links.sharedGroup(roles,links)){Vault.clearGroup(this);syncEnabled=links.length()>0;status=getString(R.string.pair_again);}
  roles.clear();for(int i=0;i<links.length();i++){JSONObject l=links.getJSONObject(i);roles.put(l.getString("peer"),l.getString("role"));peers.put(l.getString("peer"),l.optString("name"));}
  save();
 }
 void saveLinks(JSONArray changed)throws Exception{links=changed;Vault.saveLinks(this,links.toString());rpc(obj("op","links","links",links));}
 Set<String> online(){Set<String> on=new HashSet<>();long now=SystemClock.elapsedRealtime();for(var e:seen.entrySet())if(now-e.getValue()<10000L)on.add(e.getKey());return on;}
 void sendStatus()throws JSONException{if(!nativeReady)return;JSONObject s=Links.status(shared,locked(),wallEnd);if(!s.toString().equals(sentStatus)){sentStatus=s.toString();rpc(obj("op","status","shared",s));}}
 void initSync(){try{loadLinks();String g=Vault.load(this);JSONObject r=rpc(obj("op","init","device",device,"name",Build.MANUFACTURER+" "+Build.MODEL,"form",getResources().getConfiguration().smallestScreenWidthDp>=600?"tablet":"phone","addresses",broadcastAddresses(),"group",g==null?JSONObject.NULL:new JSONObject(g),"links",links,"enabled",syncEnabled));nativeReady=!r.has("error");
   if(nativeReady){sendState();rpc(obj("op","exits","exits",exits));WifiManager w=(WifiManager)getApplicationContext().getSystemService(WIFI_SERVICE);multicast=w.createMulticastLock("digital-detox-sync");multicast.setReferenceCounted(false);if(syncEnabled)multicast.acquire();}
  }catch(Exception e){status=getString(R.string.pairing_needs_setup,e.getMessage());syncEnabled=false;}}
 // Posted only when the text changes: posting it again would bring it back after it's swiped away
 String shownStatus;
 void showStatus(String text){if(text.equals(shownStatus))return;shownStatus=text;getSystemService(NotificationManager.class).notify(1,notification(text));}
 // Android requires it while the service runs. With nothing going on it can be swiped away (Android 13+).
 Notification notification(String text){PendingIntent pi=PendingIntent.getActivity(this,0,new Intent(this,MainActivity.class),PendingIntent.FLAG_IMMUTABLE);return new Notification.Builder(this,"session").setSmallIcon(android.R.drawable.ic_lock_idle_alarm).setContentTitle(getString(R.string.app_name)).setContentText(text).setContentIntent(pi).setOngoing(locked()||running()).build();}
 final Runnable tick=new Runnable(){public void run(){try{
  if(nativeReady){JSONObject polled=rpc(obj("op","poll"));Session.clockOffset=polled.optLong("clock_offset",0);JSONArray events=polled.optJSONArray("events");if(events!=null)for(int i=0;i<events.length();i++)event(events.getJSONObject(i));}
  if(lockUntil==0&&pending!=null){shared=pending;pending=null;save();}long now=Session.now();
  if(lockUntil>0&&SystemClock.elapsedRealtime()>=lockUntil){escaped=lockKey;lockUntil=0;wallEnd=0;lockKey="";if(pending!=null){shared=pending;pending=null;}save();}
  checkSetAside();
  checkWifiDrop();
  boolean used=checkAway();
  // Not while asleep or just awake: another device may have paused or stopped it meanwhile
  boolean current=used&&catchUpUntil==0;
  Session.Phase p=Session.phase(shared,now);
  // A Pomodoro with a set number of rounds is over: back to idle, like the device that started it
  if(current&&lockUntil==0&&p.key().equals("done")){update(obj("kind","idle"));p=Session.phase(shared,now);}
  // The lock itself begins further down; meanwhile nothing else may start
  if(!checkMorning()){checkDaily();checkSchedule();checkBreakReminder();}
  // After those: a new day's lock or Pomodoro replaces one that stopped the evening before
  if(current&&resumeAfterAway())p=Session.phase(shared,Session.now());
  if(lockUntil==0&&p.locked()&&(current||!running())&&!p.key().equals(escaped)&&p.remaining()>=5000&&BlockService.instance!=null){lockKey=p.key();wallEnd=now+Math.min(p.remaining(),999*60000L);lockUntil=SystemClock.elapsedRealtime()+(wallEnd-now);save();}
  if(BlockService.instance!=null)BlockService.instance.refresh();
  sendStatus();
  showStatus(locked()?getString(R.string.notif_detox,Session.time(remaining())):running()?getString(shared.has("paused_at")?R.string.notif_pomodoro_paused:R.string.notif_pomodoro,Session.time(p.remaining())):syncEnabled?getString(R.string.notif_sync_enabled):getString(R.string.notif_ready));
 }catch(Exception e){status=e.getMessage();}handler.postDelayed(this,1000);}};
 boolean locked(){return lockUntil>SystemClock.elapsedRealtime();}long remaining(){return Math.max(0,lockUntil-SystemClock.elapsedRealtime());}
 String roleOf(String peerId){String r=roles.get(peerId);return r==null?"own":r;}
 String nameOf(String peer,String own){return nicknames.optString(peer,own==null?"":own);}
 void rename(String peer,String text){String n=Links.nickname(text);try{if(n.isEmpty())nicknames.remove(peer);else nicknames.put(peer,n);}catch(JSONException ignored){}saveNicknames();}
 void saveNicknames(){getSharedPreferences("session",0).edit().putString("nicknames",nicknames.toString()).apply();}
 /** Paired devices (id, own name) in the order of the list */
 List<Map.Entry<String,String>> sortedPeers(){List<Map.Entry<String,String>> l=new ArrayList<>(peers.entrySet());l.sort(Comparator.comparingInt(e->Links.order(roleOf(e.getKey()))));return l;}
 boolean hasOnlinePeers(){if(!syncEnabled)return false;long now=SystemClock.elapsedRealtime();for(var e:seen.entrySet())if("own".equals(roleOf(e.getKey()))&&e.getValue()!=null&&now-e.getValue()<10000L)return true;return false;}
 boolean noExitLock(){return locked()&&shared.optBoolean("no_exit",false);}
 private String localizePairingError(String msg){
  return switch(msg){
   case "Wrong code. Check it and try again." -> getString(R.string.pairing_err_wrong_code);
   case "The other device entered a different code." -> getString(R.string.pairing_err_different_code);
   case "The code has expired." -> getString(R.string.pairing_err_expired);
   case "No device answered. Is it showing the code, on the same network?" -> getString(R.string.pairing_err_no_answer);
   default -> msg;
  };
 }
 /** Your own device joins (or gives) the group; someone else's gets a link, and your own devices stay as they are */
 void paired(String peer,JSONObject e)throws Exception{
  String role=e.optString("role","own");JSONObject group=e.optJSONObject("group");
  if("own".equals(role)){
   if(group!=null){Vault.save(this,group.toString());peers.keySet().removeIf(p->!p.equals(peer)&&!roles.containsKey(p));}
   roles.remove(peer);saveLinks(Links.without(links,peer));
  }else if(group!=null){
   Set<String> on=online();JSONArray before=links;saveLinks(Links.with(links,peer,e.optString("name"),role,group,on));
   for(int i=0;i<before.length();i++){String old=before.getJSONObject(i).optString("peer");if(!old.equals(peer)&&Links.without(links,old).length()==links.length()){roles.remove(old);peers.remove(old);}}
   roles.put(peer,role);
  }
 }
 void event(JSONObject e)throws Exception {String type=e.optString("type");if(type.equals("error")){status=localizePairingError(e.optString("message"));code="";return;}String peer=e.optString("device");if(!peer.isEmpty()){peers.put(peer,e.optString("name"));if(!e.isNull("form")&&e.has("form"))forms.put(peer,e.optString("form"));seen.put(peer,SystemClock.elapsedRealtime());}
  if(type.equals("paired")){paired(peer,e);syncEnabled=true;code="";status=getString(R.string.paired_with,nameOf(peer,e.optString("name")));setSync(true);save();}
  if(type.equals("remote")&&syncEnabled){
   JSONObject s=e.optJSONObject("shared");if(!peer.isEmpty()&&s!=null)peerShared.put(peer,s);
   if("own".equals(e.optString("role"))){
    if(e.isNull("in_use"))inUse.remove(peer);else inUse.put(peer,e.optBoolean("in_use"));
    if(usedNow(peer))othersUsedAt=Session.now();
    boolean knows=computer(peer)||usedNow(peer);
    // The first moments may still bring messages from before the phone slept
    if(knows&&catchUpUntil>0&&catchUpUntil-SystemClock.elapsedRealtime()<=CATCH_UP-1500)catchUpUntil=0;
    mergeExits(e.optJSONArray("exits"));
    long t=e.optLong("time");String d=e.optString("author","0");
    if(s!=null&&(t>version||(t==version&&(new BigInteger(d).compareTo(new BigInteger(author))>0||(guessed&&knows&&d.equals(author)))))){version=t;author=d;local=false;guessed=false;if(locked())pending=s;else shared=s;send(s);save();}
   }
  }
  if(type.equals("request")&&syncEnabled&&!locked()){
   // Whether this device may ask it was already checked by the native worker
   String fromName=nameOf(e.optString("from",""),e.optString("from_name",""));int mins=Math.max(1,Math.min(180,e.optInt("minutes",10)));boolean enforce=e.optBoolean("enforce",false);
   if(enforce){dismissSuggestion();publishLocal(obj("kind","detox","ends_at",Session.now()+mins*60000L));}
   else showSuggestion(fromName,mins);
  }
 }
 void showSuggestion(String fromName,int mins){
  pendingSuggestionMinutes=mins;
  PendingIntent accept=PendingIntent.getService(this,7,new Intent(this,DetoxService.class).setAction(ACCEPT_SUGGESTION),PendingIntent.FLAG_IMMUTABLE);
  PendingIntent dismiss=PendingIntent.getService(this,8,new Intent(this,DetoxService.class).setAction(DISMISS_SUGGESTION),PendingIntent.FLAG_IMMUTABLE);
  PendingIntent open=PendingIntent.getActivity(this,0,new Intent(this,MainActivity.class),PendingIntent.FLAG_IMMUTABLE);
  getSystemService(NotificationManager.class).notify(5,new Notification.Builder(this,"daily").setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
   .setCategory(Notification.CATEGORY_REMINDER).setVisibility(Notification.VISIBILITY_PUBLIC)
   .setContentTitle(getString(R.string.notif_suggest_title,fromName,mins))
   .setContentText(getString(R.string.notif_suggest_body,mins)).setContentIntent(open)
   .setAutoCancel(true).addAction(new Notification.Action.Builder(null,getString(R.string.action_accept),accept).build())
   .addAction(new Notification.Action.Builder(null,getString(R.string.action_later),dismiss).build()).build());
 }
 void acceptSuggestion(){int mins=pendingSuggestionMinutes;dismissSuggestion();if(mins>0&&!locked())publishLocal(obj("kind","detox","ends_at",Session.now()+mins*60000L));}
 void dismissSuggestion(){pendingSuggestionMinutes=0;getSystemService(NotificationManager.class).cancel(5);}
 void send(JSONObject s){if(nativeReady)rpc(obj("op","publish","time",version,"device",author,"shared",s));}
 void sendState(){if(!local)send(pending==null?shared:pending);}
 void publish(JSONObject s){if(locked())return;shared=s;pending=null;version=Session.now();author=device;escaped="";local=false;guessed=false;save();sendState();}
 /** Stops or resumes the time of the Pomodoro that's on. Only a step newer than it, so anything started on another device meanwhile wins. */
 void adjust(JSONObject s){if(locked())return;shared=s;if(!local&&!guessed)version++;save();sendState();}
 /** Like publish, but on this phone only: the version stays, so paired devices aren't told */
 void publishLocal(JSONObject s){if(locked())return;shared=s;pending=null;escaped="";local=true;guessed=false;save();}
 /** A change to the current session (pause, stop): shared only if the session was */
 void update(JSONObject s){if(local)publishLocal(s);else publish(s);}
 void save(){JSONObject rm=new JSONObject();try{for(var e:roles.entrySet())rm.put(e.getKey(),e.getValue());}catch(Exception ignored){}getSharedPreferences("session",0).edit().putString("shared",shared.toString()).putString("pending",pending==null?null:pending.toString()).putLong("version",version).putString("author",author).putBoolean("sync",syncEnabled).putString("escaped",escaped).putLong("wallEnd",wallEnd).putString("lockKey",lockKey).putBoolean("local",local).putBoolean("guessed",guessed).putString("exits",exits.toString()).putString("set_aside",setAside==null?null:setAside.toString()).putString("roles",rm.toString()).commit();}
 int exitsLeft(){return Session.exitsLeft(exits,MorningLock.dayStart(java.time.LocalDateTime.now()));}
 /** Exits a paired device knows of: kept, so the daily limit counts them (merged as on Windows) */
 void mergeExits(JSONArray add){if(add==null||add.length()==0)return;JSONObject r=rpc(obj("op","merge_exits","known",exits,"new",add,"now",Session.now()));JSONArray merged=r.optJSONArray("exits");if(r.optBoolean("changed")&&merged!=null){exits=merged;save();}}
 /** The emergency exit: unlocks this phone only, outside the strict window and while some of today's exits are left. False if refused. */
 boolean emergency(){if(noExitLock()||EmergencyPolicy.inStrictWindow(this,java.time.LocalDateTime.now())||exitsLeft()==0)return false;
  JSONObject used=obj("at",Session.now(),"device",device);JSONArray kept=new JSONArray();long oldest=Session.now()-48*3600000L;
  for(int i=0;i<exits.length();i++){JSONObject e=exits.optJSONObject(i);if(e!=null&&e.optLong("at")>=oldest)kept.put(e);}
  kept.put(used);exits=kept;if(nativeReady)rpc(obj("op","exits","exits",new JSONArray().put(used)));
  escaped=lockKey;lockUntil=0;wallEnd=0;lockKey="";if(pending!=null){shared=pending;pending=null;}save();if(BlockService.instance!=null)BlockService.instance.refresh();return true;}
 void setSync(boolean enabled){if(locked())return;syncEnabled=enabled;rpc(obj("op","enable","enabled",enabled));if(multicast!=null){if(enabled&&!multicast.isHeld())multicast.acquire();if(!enabled&&multicast.isHeld())multicast.release();}save();}
 void join(String c){rpc(obj("op","join","code",c));status=getString(R.string.looking_for_device);}
 void invite(String role){try{if(Vault.load(this)==null){byte[] k=new byte[32];new SecureRandom().nextBytes(k);JSONArray bytes=new JSONArray();for(byte b:k)bytes.put(b&255);JSONObject g=obj("id",new BigInteger(64,new SecureRandom()).toString(),"key",bytes);Vault.save(this,g.toString());rpc(obj("op","group","group",g));}code=rpc(obj("op","invite","role",role==null?"own":role)).optString("code");status=getString(R.string.code_valid_two_min);}catch(Exception e){status=e.getMessage();}}
 void sendRequest(String target,int minutes,boolean enforce){if(nativeReady)rpc(obj("op","request","target",target,"minutes",minutes,"enforce",enforce));}
 void unpair(){if(locked())return;setSync(false);rpc(obj("op","cancel"));rpc(obj("op","group","group",JSONObject.NULL));links=new JSONArray();rpc(obj("op","links","links",links));Vault.clear(this);nicknames=new JSONObject();saveNicknames();peers.clear();forms.clear();roles.clear();peerShared.clear();code="";status=getString(R.string.unpaired);save();}
 @Override public int onStartCommand(Intent i,int f,int id){String a=i==null?null:i.getAction();if(START_DAILY.equals(a)){if(offerUntil>0)startDaily();}else if(NOT_TODAY.equals(a))cancelOffer();
  else if(START_SET_TIME.equals(a)){if(setTime!=null)startSetTime(setTime);}else if(SKIP_SET_TIME.equals(a)){if(setTime!=null)handled(setTime);}
  else if(TAKE_BREAK.equals(a))takeBreak();else if(LATER_BREAK.equals(a))laterBreak();
  else if(ACCEPT_SUGGESTION.equals(a))acceptSuggestion();else if(DISMISS_SUGGESTION.equals(a))dismissSuggestion();
  return START_STICKY;}

 static final long CATCH_UP=10000;
 /** Anything but a phone or tablet (or too old to say what it is) */
 boolean computer(String id){String f=forms.get(id);return !"phone".equals(f)&&!"tablet".equals(f);}
 /** One too old to say whether it's used: a computer may be, a phone usually isn't */
 boolean usedNow(String id){Boolean u=inUse.get(id);return u==null?computer(id):u;}
 /** Whether someone is using another of your own devices that's online */
 boolean othersInUse(){if(syncEnabled)for(String id:online())if("own".equals(roleOf(id))&&usedNow(id))return true;return false;}
 /** Stops the focus time while none of your devices is in use. True if this one is. */
 boolean checkAway()throws JSONException{
  boolean used=getSystemService(PowerManager.class).isInteractive()&&!getSystemService(KeyguardManager.class).isKeyguardLocked();
  if(nativeReady&&(sentInUse==null||sentInUse!=used)){sentInUse=used;rpc(obj("op","in_use","in_use",used));}
  if(used){
   if(awaySince>0){
    // Another device was in use: it may have paused meanwhile, and the phone slept through it
    if(othersFollow&&syncEnabled&&!local&&running()&&!shared.has("paused_at")&&!locked()){catchUpUntil=SystemClock.elapsedRealtime()+CATCH_UP;catchUpFrom=Math.max(awaySince,othersUsedAt);}
    awaySince=0;
   }
   if(catchUpUntil>0)catchUp();
   return true;
  }
  catchUpUntil=0;
  if(awaySince==0){
   // Just started: paired devices haven't been heard yet
   if(syncEnabled&&!local&&SystemClock.elapsedRealtime()-createdAt<15000)return false;
   awaySince=Session.now();othersFollow=false;
  }
  // Once true it stays: when the phone sleeps, it no longer hears them. They pause it themselves.
  othersFollow|=othersInUse();
  if(locked()||!AwayPause.mayPause(local,othersFollow))return false;
  long at=AwayPause.pauseAt(shared,awaySince,Session.now());
  if(at>=0)adjust(AwayPause.paused(shared,at));
  return false;
 }
 /** Asks the other devices, and if none answers (asleep, off) goes on from when one was last in use */
 void catchUp()throws JSONException{
  if(!running()||shared.has("paused_at")||locked()){catchUpUntil=0;return;}
  if(SystemClock.elapsedRealtime()<catchUpUntil){refreshAddresses();return;}
  catchUpUntil=0;
  long now=Session.now(),at=AwayPause.pauseAt(shared,catchUpFrom,now);
  if(at>=0){guessed=true;adjust(AwayPause.resumed(AwayPause.paused(shared,at),now));}
 }
 /** In use again: the time goes on, unless it was paused by hand */
 boolean resumeAfterAway()throws JSONException{
  if(!running()||!shared.has("paused_at")||!shared.optBoolean("away")||locked()||offerUntil>0)return false;
  adjust(AwayPause.resumed(shared,Session.now()));
  return true;
 }

 // "Break after 45 minutes" (Schedule tab): offers a 10-minute local break after 45 min of continuous use
 void checkBreakReminder(){
  PowerManager power=getSystemService(PowerManager.class);KeyguardManager keyguard=getSystemService(KeyguardManager.class);
  boolean active=power.isInteractive()&&!keyguard.isKeyguardLocked();
  long used=breakTracker.evaluate(System.currentTimeMillis(),BreakReminder.on(this),active,BlockService.instance!=null&&BreakReminder.navigationApp(BlockService.instance.app),locked()||pomodoroActive(),setTime!=null||offerUntil>0);
  if(used==0){if(breakOffered)clearBreakOffer();return;}
  if(breakOffered)return;
  breakOffered=true;
  PendingIntent take=PendingIntent.getService(this,5,new Intent(this,DetoxService.class).setAction(TAKE_BREAK),PendingIntent.FLAG_IMMUTABLE);
  PendingIntent later=PendingIntent.getService(this,6,new Intent(this,DetoxService.class).setAction(LATER_BREAK),PendingIntent.FLAG_IMMUTABLE);
  PendingIntent open=PendingIntent.getActivity(this,0,new Intent(this,MainActivity.class),PendingIntent.FLAG_IMMUTABLE);
  getSystemService(NotificationManager.class).notify(4,new Notification.Builder(this,"daily").setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
   .setCategory(Notification.CATEGORY_REMINDER).setVisibility(Notification.VISIBILITY_PUBLIC)
   .setContentTitle(getString(R.string.notif_break_title,BreakReminder.hoursAndMinutes(used)))
   .setContentText(getString(R.string.notif_break_body,BreakReminder.BREAK/60000L)).setContentIntent(open)
   .setOnlyAlertOnce(true).addAction(new Notification.Action.Builder(null,getString(R.string.action_take_break),take).build())
   .addAction(new Notification.Action.Builder(null,getString(R.string.action_later),later).build()).build());
 }
 void clearBreakOffer(){breakOffered=false;getSystemService(NotificationManager.class).cancel(4);}
 void resetBreakReminder(){breakTracker.reset();clearBreakOffer();}
 void takeBreak(){
  resetBreakReminder();
  if(locked()||pomodoroActive()||BlockService.instance==null)return;
  long ends=Session.now()+BreakReminder.BREAK;
  try{setAside=running()?SetAside.keep(shared,local,guessed,ends):null;}catch(JSONException e){setAside=null;}
  publishLocal(obj("kind","detox","ends_at",ends));
 }
 /** Puts the paused Pomodoro back once the break is over */
 void checkSetAside(){
  if(setAside==null)return;
  SetAside.Next next=SetAside.next(setAside,shared,local,locked(),escaped,Session.now());
  if(next==SetAside.Next.WAIT)return;
  JSONObject kept=setAside;setAside=null;
  if(next==SetAside.Next.RESTORE){shared=kept.optJSONObject("shared");local=kept.optBoolean("local");guessed=kept.optBoolean("guessed");}
  save();
  if(next==SetAside.Next.RESTORE)sendState();
 }
 void laterBreak(){
  clearBreakOffer();
  breakTracker.snooze(System.currentTimeMillis());
 }

 // The Schedule tab: a notification a minute before a set time, then this phone locks (this
 // phone only, like on Windows). Skipped during a detox or a Pomodoro, which has breaks of its own.
 void checkSchedule(){
  var prefs=getSharedPreferences("schedule",0);
  java.time.LocalDateTime now=java.time.LocalDateTime.now();
  Schedule.Due due=Schedule.due(Schedule.load(this),now,prefs.getString("handled",""));
  if(due==null){if(setTime!=null){setTime=null;getSystemService(NotificationManager.class).cancel(3);}return;}
  if(locked()||running()){handled(due);return;}
  long until=java.time.Duration.between(now,due.at()).toMillis();
  if(until<=0){startSetTime(due);return;}
  setTime=due;
  PendingIntent start=PendingIntent.getService(this,3,new Intent(this,DetoxService.class).setAction(START_SET_TIME),PendingIntent.FLAG_IMMUTABLE);
  PendingIntent skip=PendingIntent.getService(this,4,new Intent(this,DetoxService.class).setAction(SKIP_SET_TIME),PendingIntent.FLAG_IMMUTABLE);
  PendingIntent open=PendingIntent.getActivity(this,0,new Intent(this,MainActivity.class),PendingIntent.FLAG_IMMUTABLE);
  getSystemService(NotificationManager.class).notify(3,new Notification.Builder(this,"daily").setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
   .setCategory(Notification.CATEGORY_REMINDER).setVisibility(Notification.VISIBILITY_PUBLIC)
   .setContentTitle(getString(R.string.notif_schedule_title,PomodoroSettings.timeText(due.at().getHour()*60+due.at().getMinute())))
   .setContentText(getString(R.string.notif_schedule_body,(until+999)/1000,due.minutes())).setContentIntent(open)
   .setOnlyAlertOnce(true).setOngoing(true).addAction(new Notification.Action.Builder(null,getString(R.string.action_start_now),start).build())
   .addAction(new Notification.Action.Builder(null,getString(R.string.action_skip),skip).build()).build());
 }
 /** Done with this set time: started, skipped, or let go */
 void handled(Schedule.Due due){
  getSharedPreferences("schedule",0).edit().putString("handled",due.key()).apply();
  setTime=null;getSystemService(NotificationManager.class).cancel(3);
 }
 void startSetTime(Schedule.Due due){
  handled(due);
  if(locked()||running())return;
  publishLocal(obj("kind","detox","ends_at",Session.now()+due.minutes()*60000L));
 }

 // "Wait in the morning" (see MorningLock): the first time the phone is unlocked each day, it
 // locks right away for the chosen minutes, on this phone only. True when it started now.
 boolean checkMorning(){
  java.time.LocalDateTime now=java.time.LocalDateTime.now();
  if(!MorningLock.due(this,now)||locked())return false;
  PowerManager power=getSystemService(PowerManager.class);KeyguardManager keyguard=getSystemService(KeyguardManager.class);
  if(!power.isInteractive()||keyguard.isKeyguardLocked()||BlockService.instance==null)return false;
  MorningLock.markDone(this,now);
  // A Pomodoro that's going on (e.g. from the PC) has breaks of its own; one left paused
  // since yesterday doesn't count, and paired devices that followed it stop it too
  if(running()){
   if(!shared.has("paused_at")||shared.optLong("paused_at")>=MorningLock.dayStart(now))return false;
   if(!local)publish(obj("kind","idle"));
  }
  cancelOffer();
  int mins=MorningLock.minutes(this);
  publishLocal(obj("kind","detox","ends_at",Session.now()+mins*60000L,"no_exit",MorningLock.noExit(mins)));
  return true;
 }

 // "Start on its own each day" (see PomodoroSettings): the first time the phone is unlocked
 // after the chosen time, a notification counts down 30 s, then a Pomodoro starts here only.
 void checkDaily(){
  if(offerUntil>0){tickOffer();return;}
  java.time.LocalDateTime now=java.time.LocalDateTime.now();
  if(!PomodoroSettings.due(this,now)||locked())return;
  // Already running today (started by hand or by a paired device): nothing to offer
  if(running()&&!leftPaused()){PomodoroSettings.markDone(this,now.toLocalDate());return;}
  // Someone using the phone, past the lock screen, and breaks can block
  PowerManager power=getSystemService(PowerManager.class);KeyguardManager keyguard=getSystemService(KeyguardManager.class);
  if(!power.isInteractive()||keyguard.isKeyguardLocked()||BlockService.instance==null)return;
  PomodoroSettings.markDone(this,now.toLocalDate());
  offerUntil=SystemClock.elapsedRealtime()+30000;tickOffer();
 }
 boolean running(){return shared.optString("kind").equals("pomodoro");}
 boolean pomodoroActive(){return running()&&!shared.has("paused_at");}
 /** A Pomodoro paused before today's start time and never resumed: today's replaces it */
 boolean leftPaused(){
  if(!running()||!shared.has("paused_at"))return false;
  java.time.ZonedDateTime start=java.time.LocalDate.now().atTime(PomodoroSettings.from(this)/60,PomodoroSettings.from(this)%60).atZone(java.time.ZoneId.systemDefault());
  return shared.optLong("paused_at")<start.toInstant().toEpochMilli();
 }
 void tickOffer(){
  // Started some other way meanwhile, or a detox began
  if(locked()||(running()&&!leftPaused())){cancelOffer();return;}
  long left=offerUntil-SystemClock.elapsedRealtime();
  if(left<=0){startDaily();return;}
  PendingIntent start=PendingIntent.getService(this,1,new Intent(this,DetoxService.class).setAction(START_DAILY),PendingIntent.FLAG_IMMUTABLE);
  PendingIntent skip=PendingIntent.getService(this,2,new Intent(this,DetoxService.class).setAction(NOT_TODAY),PendingIntent.FLAG_IMMUTABLE);
  PendingIntent open=PendingIntent.getActivity(this,0,new Intent(this,MainActivity.class),PendingIntent.FLAG_IMMUTABLE);
  getSystemService(NotificationManager.class).notify(2,new Notification.Builder(this,"daily").setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
   .setCategory(Notification.CATEGORY_REMINDER).setVisibility(Notification.VISIBILITY_PUBLIC)
   .setContentTitle(getString(R.string.notif_daily_title)).setContentText(getString(R.string.notif_daily_body,(left+999)/1000)).setContentIntent(open)
   .setOnlyAlertOnce(true).setOngoing(true).addAction(new Notification.Action.Builder(null,getString(R.string.action_start_now),start).build())
   .addAction(new Notification.Action.Builder(null,getString(R.string.action_not_today),skip).build()).build());
 }
 void cancelOffer(){offerUntil=0;getSystemService(NotificationManager.class).cancel(2);}
 void startDaily(){
  cancelOffer();
  if(locked())return;
  if(running()&&!leftPaused())return;
  // One paused since an earlier day, that paired devices followed: they stop it too
  if(running()&&!local)publish(obj("kind","idle"));
  publishLocal(obj("kind","pomodoro","start",Session.now(),"plan",PomodoroSettings.plan(this)));
 }
 @Override public IBinder onBind(Intent i){return null;}
 @Override public void onDestroy(){handler.removeCallbacks(tick);unregisterReceiver(screen);if(networkCallback!=null){try{getSystemService(ConnectivityManager.class).unregisterNetworkCallback(networkCallback);}catch(Exception ignored){}networkCallback=null;}rpc(obj("op","close"));if(multicast!=null&&multicast.isHeld())multicast.release();instance=null;if(BlockService.instance!=null)BlockService.instance.refresh();super.onDestroy();}
}
