import { useEffect, useState, type ReactNode } from 'react';
import { Copy, RefreshCw, Search } from 'lucide-react';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { Button, Card, Field, Row, Select, showToast } from '../../ui';
import { formsFor, initialFields, object, overview, reports, values, type Form, type Overview, type Param, type Query, type Receipt } from './businessData';
import { tableText } from './chatMarkdown';
import { searchKey } from './control';
import { available, connections, hub, useBoard, type Identity } from './hub';
import { accountName } from './identity';
import { Pop } from './Pop';
import { signature } from './workspace';

const raw = (data: unknown) => JSON.stringify(data, null, 2);
const most = 100;

/** An answer of the shop's server: a table when it holds rows, the bare reply otherwise. */
function Result({ title, data, next }: { title: string; data: unknown; next?: () => void }) {
  const view = object(data) && data.status === 'completed' && 'value' in data ? data.value : data;
  const list = Array.isArray(view) ? view : object(view) ? Object.values(view).find((x) => Array.isArray(x) && x.some(object)) : undefined;
  const records: Record<string, unknown>[] = Array.isArray(list) ? list.filter(object) : [];
  const visible = records.slice(0, most);
  const keys = [...new Set(visible.flatMap((row) => Object.keys(row)))].slice(0, 64)
    .filter((key) => records.every((row) => typeof row[key] !== 'object' || row[key] === null));
  const cell = (row: Record<string, unknown>, key: string) => (Object.prototype.hasOwnProperty.call(row, key) ? String(row[key] ?? '') : '');
  const more = next && <Button variant="quiet" onClick={next}>Trang tiếp</Button>;
  if (!keys.length) return <Card title={title} action={more}><div className="wk-body"><pre className="wk-raw">{raw(data)}</pre></div></Card>;
  const copy = async () => {
    try {
      await writeText(tableText([keys, ...visible.map((row) => keys.map((key) => cell(row, key)))]));
      showToast({ message: 'Đã chép ' + visible.length + ' dòng.' });
    } catch { showToast({ message: 'Chưa chép được bảng. Hãy bôi đen để chép.', tone: 'danger' }); }
  };
  return (
    <Card title={title} subtitle={(visible.length < records.length ? visible.length + ' dòng đầu trên ' + records.length : records.length + ' dòng') + ' của trang này'}
      action={<><Button variant="quiet" onClick={() => void copy()}><Copy size={16} />Chép bảng</Button>{more}</>}>
      <div className="wk-scroll wk-rows"><table className="wk-table">
        <thead><tr>{keys.map((key) => <th key={key}>{key}</th>)}</tr></thead>
        <tbody>{visible.map((row, i) => <tr key={i}>{keys.map((key) => <td key={key} title={cell(row, key)}>{cell(row, key) || '…'}</td>)}</tr>)}</tbody>
      </table></div>
      <div className="wk-body"><details className="wk-fold"><summary>Phản hồi đầy đủ</summary><pre className="wk-raw">{raw(data)}</pre></details></div>
    </Card>
  );
}

function Input({ name, spec, required, value, disabled, onChange }: { name: string; spec: Param; required: boolean; value: string; disabled: boolean; onChange: (value: string) => void }) {
  const options = spec.enum || (spec.type === 'boolean' ? [true, false] : undefined);
  const say = (option: unknown) => (option === true ? 'Có' : option === false ? 'Không' : String(option));
  return (
    <Field label={name + (required ? ' *' : '')}>
      {options ? <Select label={name} value={value} placeholder="Chọn" disabled={disabled} onValueChange={onChange}
        options={[...(required ? [] : [{ value: '', label: 'Không chọn' }]), ...options.map((option) => ({ value: String(option), label: say(option) }))]} />
        : <input className="l-input" value={value} disabled={disabled} required={required} type={spec.format === 'date' ? 'date' : 'text'}
          placeholder={spec.type === 'array' ? 'Ngăn cách bằng dấu phẩy' : spec.description} onChange={(e) => onChange(e.target.value)} />}
    </Field>
  );
}

/** Looks things up in the shop through one Codex account's own connection. It only reads. */
function Reader({ account, picker }: { account: Identity; picker: ReactNode }) {
  const [servers, setServers] = useState<string[]>([]);
  const [key, choose] = useState(''), [error, warn] = useState(''), [busy, wait] = useState(false);
  const [info, save] = useState<Overview>(), [term, find] = useState(''), [code, select] = useState('');
  const [books, setBooks] = useState<ReturnType<typeof reports>>();
  const [forms, load] = useState<Form[]>([]), [variant, pick] = useState(0), [fields, edit] = useState<Record<string, string>>({});
  const [result, show] = useState<Receipt>(), [command, setCommand] = useState(''), [rights, open] = useState(false);
  const form: Form | undefined = forms[variant];
  const base = { action: 'connections', kind: account.kind, slot: account.slot, email: account.email, space: account.space };
  useEffect(() => {
    let live = true;
    hub<{ servers: Record<string, boolean>; missing?: string[] }>({ ...base, op: 'list' }).then((data) => {
      if (!live) return;
      const list = Object.keys(data.servers).filter((name) => data.servers[name] && !data.missing?.includes(name));
      if (!('codex_apps' in data.servers)) list.push('codex_apps');
      setServers(list);
      choose(list.find((name) => /moc.?sinh|dnminh/i.test(name)) || list[0] || '');
    }).catch(() => { if (live) warn('Chưa đọc được cấu hình MCP.'); });
    return () => { live = false; };
  }, []);

  const reset = (keepReports = false) => { show(undefined); warn(''); load([]); pick(0); select(''); edit({}); if (!keepReports) setBooks(undefined); };
  const say = (e: unknown) => warn(e instanceof Error ? e.message : String(e));
  async function query(kind: Query, target = '', offset?: number) {
    if (!key || busy) return;
    wait(true); warn(''); show(undefined);
    try {
      const params = (kind === 'lookup' || kind === 'bookRead') && form ? values(form, fields) : undefined;
      const reply = await hub<Receipt>({ ...base, op: 'business', confirm: true, key, query: kind, code: target, params, offset,
        user: info?.nguoiDung.ma, entity: info?.phapNhan, profile: info?.cheDo, revision: form?.revision });
      if (kind === 'overview') { save(overview(reply.data)); reset(); }
      else if (kind === 'books') { const page = reports(reply.data); reset(true); setBooks(page); }
      else if (kind === 'schema' || kind === 'bookForm') { const next = formsFor(reply.data, target); edit(initialFields(next[0], info?.phapNhan || '')); pick(0); load(next); }
      else show(reply);
    } catch (e) { say(e); }
    finally { wait(false); }
  }
  /** Another shape of the same lookup starts from its own fixed values. */
  const reshape = (index: number) => {
    show(undefined); warn('');
    try { edit(initialFields(forms[index], info?.phapNhan || '')); pick(index); } catch (e) { say(e); }
  };
  const kinds = books?.items ?? info?.traCuu.filter((x) => searchKey(x.loai + ' ' + x.moTa).includes(searchKey(term))) ?? [];
  const next = object(result?.data) && object(result.data.conTiep) ? result.data.conTiep.boQua : undefined;
  const shape = (f: Form, i: number) => Object.entries(f.properties).filter(([, v]) => v.const !== undefined).map(([name, v]) => name + ' = ' + v.const).join(', ') || f.required?.join(', ') || 'Mẫu ' + (i + 1);
  return <>
    <div className="wk-two">
      <Card title="Kết nối cửa hàng" subtitle="Chỉ đọc số liệu, không ghi gì. Nội dung không vào hội thoại hay ghi nhớ.">
        <div className="wk-body">
          <div className="dn-pair">
            {picker}
            <Field label="Máy chủ MCP"><Select label="Máy chủ MCP" value={key} placeholder="Chưa có máy chủ" disabled={busy} onValueChange={(value) => { choose(value); save(undefined); reset(); }} options={servers.map((name) => ({ value: name, label: name }))} /></Field>
          </div>
          <div className="wk-line">
            <Button variant={info ? 'soft' : 'primary'} disabled={busy || !key} onClick={() => { save(undefined); reset(); void query('overview'); }}><RefreshCw size={16} className={busy ? 'dh-spin' : undefined} />Đọc quyền và danh mục</Button>
            <Button variant="quiet" disabled={busy} onClick={() => connections(account.slot)}>Quản lý kết nối</Button>
          </div>
          {busy && <p role="status" className="wk-muted">Đang đọc từ máy chủ…</p>}
          {error && <p role="alert" className="wk-bad">{error}</p>}
          {info && <div className="l-card wk-inset">
            <Row title="Người dùng" trailing={info.nguoiDung.ten} /><Row title="Chế độ" trailing={info.cheDo} /><Row title="Cửa hàng" trailing={info.phapNhan} />
          </div>}
        </div>
      </Card>
      {info && <Card title={books ? 'Báo cáo kế toán' : 'Tra cứu'} subtitle={kinds.length + (books ? ' báo cáo trong trang này' : ' loại tra cứu')} className="wk-lookup">
        <form className="wk-body" onSubmit={(e) => { e.preventDefault(); void query(books ? 'bookRead' : 'lookup', code); }}>
          <Field label="Tìm theo tên hoặc nội dung"><input className="l-input" maxLength={240} value={term} placeholder="Ví dụ: tồn kho" disabled={busy} onChange={(e) => { find(e.target.value); reset(); }} /></Field>
          <div className="wk-line">
            <Button disabled={busy} onClick={() => void query('books', term)}>Tìm báo cáo kế toán</Button>
            {books && <Button variant="quiet" disabled={busy} onClick={() => { find(''); reset(); }}>Về tra cứu</Button>}
            {books?.next !== undefined && <Button variant="quiet" disabled={busy} onClick={() => void query('books', term, books.next)}>Trang báo cáo tiếp</Button>}
          </div>
          <Field label="Loại tra cứu"><Select label="Loại tra cứu" value={code} disabled={busy || !kinds.length} placeholder={kinds.length ? 'Chọn loại tra cứu' : 'Không có mục nào được phép đọc'}
            onValueChange={(value) => { reset(true); select(value); void query(books ? 'bookForm' : 'schema', value); }}
            options={kinds.map((x) => ({ value: x.loai, label: books ? x.moTa : x.loai, hint: books ? undefined : x.moTa }))} /></Field>
          {forms.length > 1 && <Field label="Cách tra"><Select label="Cách tra" value={String(variant)} disabled={busy} onValueChange={(value) => reshape(Number(value))} options={forms.map((f, i) => ({ value: String(i), label: shape(f, i) }))} /></Field>}
          {form && <>
            {Object.keys(form.properties).length > 0 && <div className="dn-pair">{Object.entries(form.properties).map(([name, spec]) => <Input key={name} name={name} spec={spec} required={!!form.required?.includes(name)}
              value={fields[name] || ''} disabled={busy || name === 'legalEntityId' || spec.const !== undefined} onChange={(value) => { show(undefined); edit({ ...fields, [name]: value }); }} />)}</div>}
            <div className="wk-line"><Button type="submit" variant="primary" disabled={busy}><Search size={16} />Tra cứu</Button></div>
          </>}
        </form>
      </Card>}
    </div>
    {result && <Result title={kinds.find((x) => x.loai === code)?.moTa || result.tool} data={result.data}
      next={typeof next === 'number' && Number.isSafeInteger(next) && result.tool.endsWith('tra_cuu') ? () => void query('lookup', code, next) : undefined} />}
    {info && <Card title="Phạm vi kết nối" subtitle="Quyền do máy chủ kiểm tra. Màn này không gửi giao dịch nào.">
      <Row title="Địa điểm và quyền" trailing={<Button variant="quiet" onClick={() => open(true)}>Xem</Button>} />
      <Row title="Danh mục nghiệp vụ" subtitle={info.nghiepVuGhi && (Number(info.nghiepVuGhi.moQuaCong?.length) || 0) + ' nghiệp vụ mở qua cổng, ' + (Number(info.nghiepVuGhi.canPhienThietBi) || 0) + ' cần thiết bị'}
        trailing={<Button variant="quiet" disabled={busy} onClick={() => void query('catalog')}>Xem</Button>} />
      <Row title="Điều kiện để được ghi" subtitle="Nhập mã nghiệp vụ để xem trước khi giao cho AI" trailing={<>
        <input className="l-input wk-code" value={command} maxLength={64} disabled={busy} aria-label="Mã nghiệp vụ" placeholder="Mã nghiệp vụ" onChange={(e) => { show(undefined); setCommand(e.target.value.toUpperCase()); }} />
        <Button disabled={busy || !command} onClick={() => void query('command', command)}>Xem</Button>
      </>} />
    </Card>}
    {rights && info && <Pop title="Địa điểm và quyền" close={() => open(false)}><div className="dn-form"><pre>{raw({ noi: info.noi, quyen: info.quyen })}</pre></div></Pop>}
  </>;
}

/** The shop's own figures, read through the connection a Codex account already has. */
export function Business() {
  const { accounts } = useBoard();
  const choices = accounts.filter((a) => a.kind === 'codex' && a.slot !== 'desktop' && a.email && available(a));
  const [selected, pick] = useState('');
  const account = choices.find((a) => signature(a) === selected) || choices[0];
  return (
    <section className="ws-page" aria-label="Cửa hàng">
      <div className="wk wk-shop">
        {account ? <Reader key={signature(account)} account={account} picker={
          <Field label="Hồ sơ Codex"><Select label="Hồ sơ Codex" value={signature(account)} onValueChange={pick} options={choices.map((a) => ({ value: signature(a), label: accountName(a.slot), hint: a.email }))} /></Field>} />
          : <Card><div className="wk-blank"><strong>Chưa có tài khoản Codex nào sẵn sàng</strong><span>Cửa hàng đọc qua kết nối của một tài khoản Codex đã đăng nhập.</span></div></Card>}
      </div>
    </section>
  );
}
