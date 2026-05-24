/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"
#ifdef SW_DLLIMPLEMENTATION
#undef SW_DLLIMPLEMENTATION
#endif


#include <vcl/svapp.hxx>
#include <flddat.hxx>
#include <docufld.hxx>
#ifndef _GLOBALS_HRC
#include <globals.hrc>
#endif
#include <chpfld.hxx>
#ifndef _FLDTDLG_HRC
#include <fldtdlg.hrc>
#endif
#ifndef _FLDUI_HRC
#include <fldui.hrc>
#endif
#ifndef _FLDDOK_HXX
#include <flddok.hxx>
#endif
#include <swmodule.hxx>
#ifndef _VIEW_HXX
#include <view.hxx>
#endif
#include <wrtsh.hxx>
#include <svl/zformat.hxx>

#include <index.hrc>

#define USER_DATA_VERSION_1 "1"
#define USER_DATA_VERSION USER_DATA_VERSION_1

/*--------------------------------------------------------------------
	Beschreibung:
 --------------------------------------------------------------------*/

SwFldDokPage::SwFldDokPage(Window* pWindow, const SfxItemSet& rCoreSet ) :
	SwFldPage( pWindow, SW_RES( TP_FLD_DOK ), rCoreSet ),

	aTypeFT			(this, SW_RES(FT_DOKTYPE)),
	aTypeLB			(this, SW_RES(LB_DOKTYPE)),
	aSelectionFT	(this, SW_RES(FT_DOKSELECTION)),
	aSelectionLB	(this, SW_RES(LB_DOKSELECTION)),
	aValueFT		(this, SW_RES(FT_DOKVALUE)),
	aValueED		(this, SW_RES(ED_DOKVALUE)),
	aLevelED		(this, SW_RES(ED_DOKLEVEL)),
	aDateOffsetED   (this, SW_RES(ED_DOKDATEOFF)),

	aFormatFT		(this, SW_RES(FT_DOKFORMAT)),
	aFormatLB		(this, SW_RES(LB_DOKFORMAT)),
	aNumFormatLB	(this, SW_RES(LB_DOKNUMFORMAT)),
	aFixedCB		(this, SW_RES(CB_DOKFIXEDCONTENT)),

	sDateOffset		(SW_RES(STR_DOKDATEOFF)),
	sTimeOffset		(SW_RES(STR_DOKTIMEOFF)),
	aRootOpened		(SW_RES(BMP_DOKROOT_OPENED)),
	aRootClosed		(SW_RES(BMP_DOKROOT_CLOSED))
{
	FreeResource();

	aSelectionLB.SetDoubleClickHdl(LINK(this, SwFldDokPage, InsertHdl));
	aFormatLB.SetDoubleClickHdl(LINK(this, SwFldDokPage, InsertHdl));
	aNumFormatLB.SetDoubleClickHdl(LINK(this, SwFldDokPage, NumFormatHdl));

	aLevelED.SetMax(MAXLEVEL);
	aDateOffsetED.SetMin(LONG_MIN);
	aDateOffsetED.SetMax(LONG_MAX);
    //enable 'active' language selection
    aNumFormatLB.SetShowLanguageControl(sal_True);
}

/*--------------------------------------------------------------------
	Beschreibung:
 --------------------------------------------------------------------*/


/*--------------------------------------------------------------------
	Beschreibung:
 --------------------------------------------------------------------*/

void SwFldDokPage::AddSubType(sal_uInt16 nTypeId)
{
	sal_uInt16 nPos = aSelectionLB.InsertEntry(SwFieldType::GetTypeStr(nTypeId));
    aSelectionLB.SetEntryData(nPos, reinterpret_cast<void*>(nTypeId));
}

/*--------------------------------------------------------------------
	Beschreibung:
 --------------------------------------------------------------------*/

IMPL_LINK( SwFldDokPage, SubTypeHdl, ListBox *, EMPTYARG )
{
	sal_uInt16 nPos = aSelectionLB.GetSelectEntryPos();
	if(nPos == LISTBOX_ENTRY_NOTFOUND)
		nPos = 0;

	sal_uInt16 nTypeId = (sal_uInt16)(sal_uLong)aSelectionLB.GetEntryData(nPos);
	FillFormatLB(nTypeId);

	sal_uInt16 nTextRes = 0;
	switch (nTypeId)
	{
	case TYP_CHAPTERFLD:
		nTextRes = STR_LEVEL;
		break;

	case TYP_PREVPAGEFLD:
	case TYP_NEXTPAGEFLD:
		nTextRes = SVX_NUM_CHAR_SPECIAL == (sal_uInt16)(sal_uLong)aFormatLB.GetEntryData(
										aFormatLB.GetSelectEntryPos() )
						? STR_VALUE : STR_OFFSET;
		break;

	case TYP_PAGENUMBERFLD:
		nTextRes = STR_OFFSET;
		break;
	}

	if( nTextRes )
		aValueFT.SetText( SW_RESSTR( nTextRes ));

	return 0;
}

/*--------------------------------------------------------------------
	Beschreibung:
 --------------------------------------------------------------------*/

sal_uInt16 SwFldDokPage::FillFormatLB(sal_uInt16 nTypeId)
{
	// Format-Listbox fuellen
	aFormatLB.Clear();

	if (nTypeId == TYP_AUTHORFLD)
		return aFormatLB.GetEntryCount();

	sal_uInt16 nSize = GetFldMgr().GetFormatCount(nTypeId, sal_False, IsFldDlgHtmlMode());

	for( sal_uInt16 i = 0; i < nSize; ++i )
	{
		sal_uInt16 nPos = aFormatLB.InsertEntry(GetFldMgr().GetFormatStr(nTypeId, i));
		sal_uInt16 nFmtId = GetFldMgr().GetFormatId( nTypeId, i );
        aFormatLB.SetEntryData( nPos, reinterpret_cast<void*>( nFmtId ));
		if (IsFldEdit() && nFmtId == (GetCurField()->GetFormat() & ~AF_FIXED))
			aFormatLB.SelectEntryPos( nPos );
	}

	if( nSize && !aFormatLB.GetSelectEntryCount() )
	{
		aFormatLB.SelectEntry( SW_RESSTR(FMT_NUM_PAGEDESC) );
		if( !aFormatLB.GetSelectEntryCount() )
		{
			aFormatLB.SelectEntry( SW_RESSTR(FMT_NUM_ARABIC) );
			if( !aFormatLB.GetSelectEntryCount() )
				aFormatLB.SelectEntryPos( 0 );
		}
	}

	FormatHdl();

	return nSize;
}

/*--------------------------------------------------------------------
	Beschreibung:
 --------------------------------------------------------------------*/



/*--------------------------------------------------------------------
	Beschreibung:
 --------------------------------------------------------------------*/

SfxTabPage* __EXPORT SwFldDokPage::Create( 	Window* pParent,
						const SfxItemSet& rAttrSet )
{
	return ( new SwFldDokPage( pParent, rAttrSet ) );
}

/*--------------------------------------------------------------------
	Beschreibung:
 --------------------------------------------------------------------*/

sal_uInt16 SwFldDokPage::GetGroup()
{
	return GRP_DOC;
}

/* -----------------12.01.99 10:09-------------------
 *
 * --------------------------------------------------*/
void	SwFldDokPage::FillUserData()
{
	String sData( String::CreateFromAscii(
						RTL_CONSTASCII_STRINGPARAM( USER_DATA_VERSION )));
	sData += ';';
	sal_uInt16 nTypeSel = aTypeLB.GetSelectEntryPos();
	if( LISTBOX_ENTRY_NOTFOUND == nTypeSel )
		nTypeSel = USHRT_MAX;
	else
        nTypeSel = sal::static_int_cast< sal_uInt16 >(reinterpret_cast< sal_uIntPtr >(aTypeLB.GetEntryData( nTypeSel )));
	sData += String::CreateFromInt32( nTypeSel );
	SetUserData(sData);
}
