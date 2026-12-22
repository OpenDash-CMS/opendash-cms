// Loaded only with the administrator's uncached public toolbar.
const root = document.querySelector('#od-admin-bar [data-od-cache]');
if (root) {
  const status = root.querySelector('[role=status]');
  const check = root.querySelector('[data-check]');
  const path = location.pathname;
  const vi = document.documentElement.lang.startsWith('vi');
  const labels = vi
    ? {cached:'Đã lưu cache',not_cached:'Chưa lưu cache',warming:'Đang làm nóng',disabled:'Đã tắt',bypass:'Bỏ qua',unavailable:'Không có thông tin'}
    : {cached:'Cached',not_cached:'Not cached',warming:'Warming up',disabled:'Disabled',bypass:'Bypassed',unavailable:'Unavailable'};
  if (vi) {
    root.querySelector('summary').textContent='Cache trang ▾';
    root.querySelector('p').textContent='Bản dành cho khách. Phiên đăng nhập bỏ qua cache.';
    check.textContent='Kiểm tra trang này';
    root.querySelector('[data-settings]').textContent='Cài đặt hiệu năng';
    root.querySelector('[data-clear]').textContent='Xóa toàn bộ cache';
  }
  if (!location.search) check.href += '&path=' + encodeURIComponent(path);
  function close() {
    root.open = false;
    root.querySelector('summary').focus();
  }
  document.addEventListener('keydown', e => { if (e.key==='Escape' && root.open) close(); });
  document.addEventListener('click', e => { if(root.open && !root.contains(e.target)) root.open=false; });
  let current;
  root.addEventListener('toggle', async () => {
    current?.abort();
    if (!root.open) return;
    if (location.search) {
      status.textContent = labels.bypass;
      return;
    }
    status.textContent='…';
    const controller=current=new AbortController();
    try {
      const response=await fetch('/api/admin/settings/performance/guest-status?path='+encodeURIComponent(path),{
        signal:controller.signal, credentials:'same-origin', redirect:'error',cache:'no-store',
      });
      if(!response.ok)throw Error();
      const {state,reason,detail}=await response.json();
      const hints=vi ? {unsupported_theme:'Chỉ hỗ trợ Starter tích hợp',extension:'Kiểm tra tiện ích',commerce:'Cửa hàng đang bật'}
        : {unsupported_theme:'Built-in Starter required',extension:'Check extension compatibility',commerce:'Commerce enabled'};
      if(!controller.signal.aborted) status.textContent=(labels[state]||labels.unavailable)+(state==='bypass'?' · '+(hints[detail]||reason):'');
    } catch {
      if(!controller.signal.aborted)status.textContent=labels.unavailable;
    }
  });
}
